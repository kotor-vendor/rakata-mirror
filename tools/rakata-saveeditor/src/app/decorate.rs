//! Turning an identifier a save carries into something a person recognises.
//!
//! # The identifier is the truth
//!
//! A save stores `g_w_blstrpstl001`. `Blaster Pistol` is a name looked up in the
//! player's installation, and it is a decoration layered over the identifier
//! rather than a replacement for it. With an install, the name with the
//! identifier beside it; without, the identifier alone in the space the name
//! would have taken. Nothing ever shows only a name, because only the
//! identifier is a fact about the save.
//!
//! Item names, journal stage text, portraits and soundset names all go missing
//! together for the same reason, across panels that otherwise share nothing.
//! One idiom, learned once.
//!
//! # Absent and unreadable are not the same answer
//!
//! A tier walk answers `None` both for a resource nothing in the install has
//! and for one that every holder failed to read, and those want opposite
//! responses. A save naming an item this install does not ship is a finding: it
//! is what a modded save opened against vanilla looks like, and rendering it
//! the same as "no install" throws away the thing the user most needs to know.
//!
//! So the reporting walk is used rather than the plain one, and the defects it
//! carries are read rather than discarded.

use std::collections::HashMap;

use rakata_core::{ResRef, ResourceTypeCode};
use rakata_extract::InstallContent;
use rakata_formats::content_source::ContentSource as _;

/// What is known about one identifier, and how it should read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Decoration {
    /// No installation is resolving anything.
    ///
    /// The identifier alone, and not flagged: nothing is wrong, there is just
    /// nothing to look it up in.
    NoInstall,
    /// Resolved cleanly.
    Named(String),
    /// Resolved, and a tier that holds it could not be read.
    ///
    /// Somebody whose override is damaged is being served a lower tier's copy
    /// without knowing. This is the only place the editor would ever notice.
    NamedOverDamage(String),
    /// The installation does not have it.
    ///
    /// A save referencing content the current install does not ship, which is
    /// what a modded save opened against vanilla looks like.
    Missing,
    /// The installation has it and it will not read.
    Unreadable,
}

impl Decoration {
    /// Whether this wants the user's attention rather than just rendering.
    pub(super) const fn is_flagged(&self) -> bool {
        match self {
            Self::NoInstall | Self::Named(_) => false,
            Self::NamedOverDamage(_) | Self::Missing | Self::Unreadable => true,
        }
    }

    /// The name to show, when there is one.
    pub(super) fn name(&self) -> Option<&str> {
        match self {
            Self::Named(name) | Self::NamedOverDamage(name) => Some(name),
            Self::NoInstall | Self::Missing | Self::Unreadable => None,
        }
    }

    /// The sentence explaining a flag, or `None` when there is nothing to say.
    pub(super) const fn why(&self) -> Option<&'static str> {
        match self {
            Self::NoInstall | Self::Named(_) => None,
            Self::NamedOverDamage(_) => {
                Some("a damaged tier holds this too, so a lower one answered")
            }
            Self::Missing => Some("this installation does not have it"),
            Self::Unreadable => Some("this installation has it and it will not read"),
        }
    }
}

/// Names already looked up, so a redraw costs nothing.
///
/// The walk allocates a defect vector per call, so asking it once per rendered
/// row per frame is the shape that makes a list of a few hundred items feel
/// slow for no reason. Keyed by identifier and type together, because the same
/// name under two types is two resources.
#[derive(Debug, Default)]
pub(super) struct Names {
    known: HashMap<(ResRef, ResourceTypeCode), Decoration>,
}

impl Names {
    /// What to show for one identifier, computed once and remembered.
    ///
    /// `label` is the field the name lives under, which is the caller's
    /// because there is no single one: items and triggers carry
    /// `LocalizedName`, placeables and doors carry `LocName`, and a creature
    /// has two name fields and no field holding both.
    ///
    /// `content` is borrowed rather than built here. It owns the talk table
    /// every name lookup goes through, and one built per call would read
    /// `dialog.tlk` once per identifier in the save: a caller looking up a
    /// list of items should pay for that once, not once per row.
    pub(super) fn of(
        &mut self,
        content: &mut InstallContent<'_>,
        resref: ResRef,
        resource_type: ResourceTypeCode,
        label: &str,
    ) -> &Decoration {
        self.known
            .entry((resref, resource_type))
            .or_insert_with(|| decorate(content, &resref, resource_type, label))
    }

    /// Forgets everything, for when the installation being resolved against
    /// changes.
    pub(super) fn clear(&mut self) {
        self.known.clear();
    }
}

/// The five states, read off one reporting walk.
fn decorate(
    content: &mut InstallContent<'_>,
    resref: &ResRef,
    resource_type: ResourceTypeCode,
    label: &str,
) -> Decoration {
    let vfs = content.vfs();
    // Asked first, because with no installation every other answer below would
    // be "missing", which would flag every identifier in the save as a finding
    // when the truth is that nothing was looked in.
    if vfs.game_root().is_none() {
        return Decoration::NoInstall;
    }

    let resolution = vfs.resolve_reporting(resref, resource_type);
    let damaged = !resolution.defects.is_empty();
    let hit = resolution.hit.is_some();
    drop(resolution);

    // A second walk rather than reading the bytes in hand: the content source
    // owns the talk table this needs, and handing it bytes would mean this
    // knowing how a blueprint carries its name.
    let name = hit
        .then(|| content.localized(resref, resource_type, label))
        .flatten();
    classify(hit, damaged, name)
}

/// The state a walk's outcome lands in.
///
/// Split from the walk so the table can be read and tested as a table. The
/// three inputs are independent and the combinations are few, which is exactly
/// the shape where an arm gets written wrong once and nobody notices.
fn classify(hit: bool, damaged: bool, name: Option<String>) -> Decoration {
    match (hit, damaged, name) {
        (true, false, Some(name)) => Decoration::Named(name),
        (true, true, Some(name)) => Decoration::NamedOverDamage(name),
        // Resolved, and the bytes would not yield a name. The installation
        // does have it, so calling this missing would be a false statement
        // about the installation rather than a vague one.
        (true, _, None) => Decoration::Unreadable,
        (false, false, _) => Decoration::Missing,
        (false, true, _) => Decoration::Unreadable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_extract::GameVfs;

    /// Without an installation nothing is flagged, because nothing was looked
    /// in. Flagging here would mark every identifier in the save as a finding.
    #[test]
    fn no_installation_is_not_a_finding() {
        let vfs = GameVfs::new();
        let mut names = Names::default();
        let mut content = InstallContent::new(&vfs);
        let found = names.of(
            &mut content,
            ResRef::new("g_w_blstrpstl001").expect("a resref"),
            rakata_core::ResourceType::Uti.into(),
            "LocalizedName",
        );
        assert_eq!(found, &Decoration::NoInstall);
        assert!(!found.is_flagged());
        assert!(found.name().is_none(), "there is nothing to name it with");
        assert!(found.why().is_none());
    }

    /// The two ways of having no name are different findings and read
    /// differently, which is the whole reason the reporting walk is used.
    #[test]
    fn absent_and_unreadable_say_different_things() {
        assert_ne!(Decoration::Missing.why(), Decoration::Unreadable.why());
        assert!(Decoration::Missing.is_flagged());
        assert!(Decoration::Unreadable.is_flagged());

        // A clean hit is the only named state that is not flagged, so a user
        // is not warned about the ordinary case.
        let named = Decoration::Named("Blaster Pistol".to_owned());
        assert!(!named.is_flagged());
        assert_eq!(named.name(), Some("Blaster Pistol"));

        // A hit over a damaged tier still names the thing, and still says so.
        let over = Decoration::NamedOverDamage("Blaster Pistol".to_owned());
        assert_eq!(over.name(), Some("Blaster Pistol"));
        assert!(over.is_flagged(), "silently serving a lower tier");
    }

    /// Every combination of the three inputs, because the table is small
    /// enough to state and the arms are easy to write the wrong way round.
    ///
    /// The row that earns this is a hit whose bytes yield no name. The
    /// installation demonstrably has the resource, so the answer cannot be the
    /// one that says it does not.
    #[test]
    fn the_table_says_what_is_true_of_the_installation() {
        let name = || Some("Blaster Pistol".to_owned());
        assert_eq!(
            classify(true, false, name()),
            Decoration::Named("Blaster Pistol".to_owned())
        );
        assert_eq!(
            classify(true, true, name()),
            Decoration::NamedOverDamage("Blaster Pistol".to_owned())
        );
        assert_eq!(
            classify(true, false, None),
            Decoration::Unreadable,
            "a resolved resource was reported as one the installation lacks"
        );
        assert_eq!(classify(true, true, None), Decoration::Unreadable);
        assert_eq!(classify(false, false, name()), Decoration::Missing);
        assert_eq!(classify(false, true, name()), Decoration::Unreadable);
        assert_eq!(classify(false, false, None), Decoration::Missing);
        assert_eq!(classify(false, true, None), Decoration::Unreadable);
    }

    /// An installation this machine holds, or `None` to skip.
    ///
    /// `RAKATA_K1_GAME_DIR` is the same variable the other tools take, so one
    /// export covers the workspace. Skipping is reported rather than silent:
    /// a test that quietly passes because it never ran is the one shape of
    /// green that means nothing.
    fn installed() -> Option<GameVfs> {
        let Some(root) = std::env::var_os("RAKATA_K1_GAME_DIR") else {
            eprintln!("SKIPPED: RAKATA_K1_GAME_DIR is not set, so no name was resolved");
            return None;
        };
        match GameVfs::from_game_root(&root) {
            Ok(vfs) => Some(vfs),
            Err(error) => {
                eprintln!("SKIPPED: {:?} would not mount: {error}", root);
                None
            }
        }
    }

    /// A real installation turns an identifier into a name.
    ///
    /// The end of the path every panel's decoration runs through, and the one
    /// thing the other tests here cannot show: they all run against an empty
    /// resolver, where the answer is `NoInstall` whether the lookup works or
    /// not.
    #[test]
    fn an_installed_game_resolves_an_identifier_to_a_name() {
        let Some(vfs) = installed() else { return };
        let mut names = Names::default();

        let mut content = InstallContent::new(&vfs);
        let found = names.of(
            &mut content,
            ResRef::new("g_w_blstrpstl001").expect("a resref"),
            rakata_core::ResourceType::Uti.into(),
            "LocalizedName",
        );

        let named = found
            .name()
            .unwrap_or_else(|| panic!("the installation resolved nothing: {found:?}"));
        assert!(!named.trim().is_empty(), "resolved to an empty name");
        assert!(
            !named.eq_ignore_ascii_case("g_w_blstrpstl001"),
            "the identifier came back as its own name, so nothing was looked up"
        );
    }

    /// Looking one up twice runs the walk once. The walk allocates per call,
    /// and a list redraws every frame.
    #[test]
    fn a_name_is_looked_up_once() {
        let vfs = GameVfs::new();
        let mut content = InstallContent::new(&vfs);
        let mut names = Names::default();
        let resref = ResRef::new("g_w_blstrpstl001").expect("a resref");
        let uti = rakata_core::ResourceType::Uti.into();

        for _ in 0..3 {
            names.of(&mut content, resref, uti, "LocalizedName");
        }
        assert_eq!(
            names.known.len(),
            1,
            "three asks for one identifier remembered more than one answer"
        );

        names.clear();
        assert_eq!(
            names.known.len(),
            0,
            "changing installation has to forget the old one's answers"
        );
    }
}
