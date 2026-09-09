//! What each tier of an install holds for a resource, and which one wins.
//!
//! # This is the question the record cannot answer
//!
//! A record says what this tool wrote. It knows nothing about a patcher's work
//! or a file somebody copied in, so it can never say what is installed. That is
//! answered by reading the install, which is what this does, and the two are
//! kept apart because merging them is how a receipt starts claiming to be a
//! manifest.
//!
//! # Shadowing rather than replacing
//!
//! The override sits above the module tiers, so a loose file put there shadows
//! a module's copy rather than destroying it, and removing the file brings the
//! module's copy back. That is worth knowing before installing and worth seeing
//! afterwards, because it is the difference between having lost a patch and
//! merely not loading it.
//!
//! # Two findings, both invisible without the shipped content indexed
//!
//! A module copy that differs from the archived one is a patch, made visible
//! without knowing who applied it. An override file above such a copy is a mod
//! shadowing that patch, which is somebody having installed two things and
//! getting one.
//!
//! # Scoped by resource type
//!
//! The walk reads every copy of every resource of the types asked for. An
//! install runs to gigabytes, so the caller says which types it cares about
//! rather than this deciding to read all of them.

use std::collections::BTreeMap;

use rakata_core::{ResRef, ResourceType};
use rakata_extract::{GameVfs, GameVfsError, ResourceOrigin};

use crate::record::Checksum;

/// Which tier a copy came from, at the coarseness a report needs.
///
/// Narrower than [`ResourceOrigin`], which names the container. The question
/// here is which tier wins, and that is decided by the tier rather than by
/// which BIF or which module inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// The install's override, which the engine reads first.
    Override,
    /// A module archive under `modules/`.
    Module,
    /// A mounted texture pack.
    TexturePack,
    /// The shipped content, through `chitin.key`.
    Shipped,
    /// A mounted save, or an override a caller pushed in.
    Other,
}

impl Tier {
    /// The tier a copy's origin belongs to.
    fn of(origin: &ResourceOrigin) -> Self {
        match origin {
            ResourceOrigin::OverrideDir { .. } => Self::Override,
            ResourceOrigin::Module { .. } => Self::Module,
            ResourceOrigin::TexturePack { .. } => Self::TexturePack,
            ResourceOrigin::Chitin { .. } => Self::Shipped,
            // A pushed override and a mounted save are neither of the tiers
            // this report is about, and lumping them in with the install's own
            // would say an install holds something it does not.
            _ => Self::Other,
        }
    }
}

/// One copy of a resource, and where it sits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// Which tier holds it.
    pub tier: Tier,
    /// What it holds, for telling two copies apart.
    pub checksum: Checksum,
    /// How big it is.
    pub bytes: usize,
}

/// Every copy of one resource the install holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// The resource's name.
    pub resref: ResRef,
    /// Its type.
    pub resource_type: ResourceType,
    /// Every copy, ordered by the tier that wins first.
    pub copies: Vec<Copy>,
}

impl Resource {
    /// The copy the engine loads.
    ///
    /// The first, since copies are ordered by the tier walk.
    pub fn wins(&self) -> Option<&Copy> {
        self.copies.first()
    }

    /// Whether the copies hold different content.
    ///
    /// `false` for one copy, and for several that agree. Several that agree is
    /// the ordinary case for a mod installed over the identical file it
    /// replaces, and it is not a finding.
    ///
    /// Compares length as well as checksum, so two copies read as the same only
    /// by colliding on both. That is a weaker claim than
    /// [`Collision::content`](crate::Collision::content) makes, which compares
    /// the bytes and is exact. The difference is what the two have in hand: two
    /// files in a directory are both there to stream, while these copies come
    /// out of a walk over archives and holding every one of them to compare
    /// would mean holding the install in memory.
    ///
    /// So a report saying two copies agree is saying it has found nothing to
    /// tell them apart, rather than that they are identical.
    pub fn copies_differ(&self) -> bool {
        self.copies
            .windows(2)
            .any(|pair| (pair[0].checksum, pair[0].bytes) != (pair[1].checksum, pair[1].bytes))
    }

    /// Whether something above the shipped content is shadowing it with
    /// different bytes.
    ///
    /// The finding a person installing mods wants. A resource whose override
    /// copy differs from what is below it is a mod in effect; one whose copies
    /// agree is a mod that changed nothing.
    pub fn is_shadowed(&self) -> bool {
        self.copies.len() > 1 && self.copies_differ()
    }
}

/// Every resource of the given types, with every copy each one has.
///
/// Reads the whole of every copy, so the types asked for decide what this
/// costs. Resources with one copy are included: a caller filtering to the
/// interesting ones can, and one deciding that here would make the count
/// meaningless.
///
/// # Errors
///
/// Whatever the tier walk reports. A container that will not read is a defect
/// rather than an error and is discarded here, since a report over the rest is
/// more use than none.
pub fn report(vfs: &GameVfs, types: &[ResourceType]) -> Result<Vec<Resource>, GameVfsError> {
    // Keyed on the type's extension because `ResourceType` is not ordered, and
    // an extension is one per type.
    let mut found: BTreeMap<(&'static str, ResRef), Vec<Copy>> = BTreeMap::new();
    for resource_type in types {
        vfs.for_each_resource_copy(*resource_type, |resref, data, origin| {
            found
                .entry((resource_type.extension(), *resref))
                .or_default()
                .push(Copy {
                    tier: Tier::of(&origin),
                    checksum: Checksum::of_bytes(data),
                    bytes: data.len(),
                });
        })?;
    }
    Ok(found
        .into_iter()
        .map(|((extension, resref), copies)| Resource {
            resref,
            resource_type: ResourceType::from_extension(extension),
            copies,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use rakata_core::ResourceTypeCode;
    use rakata_formats::twoda::{write_twoda_to_vec, TwoDa, TwoDaRow};
    use rakata_formats::{write_key_to_vec, Key};
    use tempfile::TempDir;

    /// A 2DA whose one cell carries `label`, so two differ by content.
    fn table(label: &str) -> Vec<u8> {
        write_twoda_to_vec(&TwoDa {
            headers: vec!["label".to_owned()],
            rows: vec![TwoDaRow {
                label: "0".to_owned(),
                cells: vec![label.to_owned()],
            }],
        })
        .expect("writes")
    }

    /// A mountable install whose override holds each named table.
    fn install(overrides: &[(&str, &str)]) -> TempDir {
        let temp = TempDir::new().expect("tempdir");
        fs::write(
            temp.path().join("chitin.key"),
            write_key_to_vec(&Key::new()).expect("writes"),
        )
        .expect("write");
        let over = temp.path().join("Override");
        fs::create_dir(&over).expect("create");
        for (name, content) in overrides {
            fs::write(over.join(format!("{name}.2da")), table(content)).expect("write");
        }
        temp
    }

    /// A resource with one copy is reported, and is not a shadowing.
    #[test]
    fn one_copy_is_reported_and_shadows_nothing() {
        let temp = install(&[("appearance", "from the override")]);
        let vfs = GameVfs::from_game_root(temp.path()).expect("mounts");

        let found = report(&vfs, &[ResourceType::TwoDa]).expect("reports");
        let one = found
            .iter()
            .find(|r| r.resref == "appearance")
            .expect("the override's table");

        assert_eq!(one.copies.len(), 1);
        assert_eq!(one.wins().expect("a winner").tier, Tier::Override);
        assert!(!one.is_shadowed());
        assert!(!one.copies_differ());
    }

    /// An override copy above a differing one is a shadowing, and the override
    /// is what wins.
    #[test]
    fn an_override_above_a_different_copy_is_a_shadowing() {
        let temp = install(&[("appearance", "from the override")]);
        // A second override source, pushed in, standing for a lower tier that
        // holds the same resref with other content.
        let mut lower = rakata_extract::OverrideSource::new();
        lower
            .add_entry(
                "appearance",
                ResourceTypeCode::from(ResourceType::TwoDa),
                table("from below"),
                "a lower tier",
            )
            .expect("adds");
        let vfs = GameVfs::from_game_root(temp.path())
            .expect("mounts")
            .with_override(lower);

        let found = report(&vfs, &[ResourceType::TwoDa]).expect("reports");
        let one = found
            .iter()
            .find(|r| r.resref == "appearance")
            .expect("the table");

        assert_eq!(one.copies.len(), 2, "{:?}", one.copies);
        assert!(
            one.copies_differ(),
            "two copies with different content agree"
        );
        assert!(one.is_shadowed());
    }

    /// Two copies holding the same bytes are not a finding.
    ///
    /// A mod installed over an identical file changes nothing, and reporting it
    /// beside a real shadowing would bury the ones that matter.
    #[test]
    fn copies_that_agree_are_not_a_shadowing() {
        let temp = install(&[("heads", "the same either way")]);
        let mut lower = rakata_extract::OverrideSource::new();
        lower
            .add_entry(
                "heads",
                ResourceTypeCode::from(ResourceType::TwoDa),
                table("the same either way"),
                "a lower tier",
            )
            .expect("adds");
        let vfs = GameVfs::from_game_root(temp.path())
            .expect("mounts")
            .with_override(lower);

        let one = report(&vfs, &[ResourceType::TwoDa])
            .expect("reports")
            .into_iter()
            .find(|r| r.resref == "heads")
            .expect("the table");

        assert_eq!(one.copies.len(), 2);
        assert!(!one.copies_differ());
        assert!(!one.is_shadowed());
    }

    /// Length is part of the comparison, not just the checksum.
    ///
    /// A checksum is thirty-two bits, so two unlike copies can land on one.
    /// Requiring the length to match as well means a false agreement has to
    /// collide on both, and the length is already carried.
    #[test]
    fn copies_of_one_checksum_and_two_lengths_differ() {
        let one = Copy {
            tier: Tier::Override,
            checksum: Checksum::of_bytes(b"whatever"),
            bytes: 10,
        };
        let other = Copy { bytes: 20, ..one };
        let resource = Resource {
            resref: ResRef::new("appearance").expect("valid"),
            resource_type: ResourceType::TwoDa,
            copies: vec![one, other],
        };

        assert!(
            resource.copies_differ(),
            "two lengths under one checksum read as the same content"
        );
        assert!(resource.is_shadowed());
    }

    /// An install holding nothing of the type asked for reports nothing.
    #[test]
    fn a_type_the_install_has_none_of_reports_nothing() {
        let temp = install(&[]);
        let vfs = GameVfs::from_game_root(temp.path()).expect("mounts");
        assert!(report(&vfs, &[ResourceType::TwoDa])
            .expect("reports")
            .is_empty());
    }
}
