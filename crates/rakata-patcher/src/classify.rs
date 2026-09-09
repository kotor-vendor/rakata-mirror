//! What each file in a payload looks like, before anybody is asked.
//!
//! # A starting point, not a decision
//!
//! Loose mods carry readmes, screenshots, alternate versions and the leavings
//! of whatever unpacked them, and four fifths do not say which of their files
//! are override content. So this offers an answer and expects to be corrected,
//! rather than either deciding or handing somebody a list to work through from
//! nothing. Forty-one payloads in the measured corpus ship a `readme.txt`, and
//! nobody should deselect that forty-one times.
//!
//! # Not a resource means the engine would not load it
//!
//! The test is whether the extension names a
//! [`ResourceType`](rakata_core::ResourceType). That is not a guess about
//! intent: `OverrideSource` skips a file whose extension names no type when it
//! mounts an override, so such a file sits there and is never read. Saying it
//! is not content and saying the engine cannot load it are one statement.
//!
//! # Ambiguity is a property of the set
//!
//! One file is a resource or it is not. Two resources landing on one name are
//! an ambiguity, and neither of them is wrong on its own. That is why it is
//! decided across the payload rather than per file, and why both are marked
//! rather than one being picked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rakata_core::ResourceType;

use crate::inventory::FileKey;

/// Why a file is not content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignored {
    /// Its extension names no resource type, so an override would not load it.
    ///
    /// Readmes, screenshots and mod-manager files. Correct rather than
    /// cautious: the resolver skips these when it mounts an override.
    NotAResource,
    /// Left behind by whatever unpacked the archive.
    ///
    /// A `__MACOSX` directory or a `._` prefixed file, which macOS writes
    /// beside the real one to carry metadata. They take the extension of the
    /// file they shadow, so the resource-type test alone would call them
    /// content.
    Unpacking,
}

/// What one file in a payload is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A resource, and nothing else in the payload lands where it does.
    Resource(ResourceType),
    /// A resource that shares its destination with another in this payload.
    ///
    /// A mod shipping alternatives is what produces these. Both are real and
    /// only one can be installed, so both are marked and neither is chosen.
    Ambiguous(ResourceType),
    /// Not content.
    Ignored(Ignored),
}

impl Kind {
    /// Whether a panel should open with this file selected.
    ///
    /// A plain resource, and nothing else. An ambiguity is unselected because
    /// picking one of two alternatives is the thing this cannot do, and an
    /// ignored file is unselected because installing it does nothing.
    pub fn starts_selected(self) -> bool {
        matches!(self, Self::Resource(_))
    }
}

/// One file and what it looks like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classified {
    /// Where it is in the payload.
    pub path: PathBuf,
    /// What it appears to be.
    pub kind: Kind,
}

/// Classifies every file in a payload.
///
/// Reads no file. Everything here is decided from the path, which is what keeps
/// it cheap enough to run over a payload before anybody has chosen anything.
pub fn classify(files: &[PathBuf]) -> Vec<Classified> {
    let mut classified: Vec<Classified> = files
        .iter()
        .map(|path| Classified {
            kind: kind_of(path),
            path: path.clone(),
        })
        .collect();

    // Where several resources answer to one name, all of them are ambiguous.
    // Counted across resources only, since an ignored file is not going to be
    // installed and cannot contend for a destination.
    let mut wanted: BTreeMap<FileKey, usize> = BTreeMap::new();
    for one in &classified {
        if matches!(one.kind, Kind::Resource(_)) {
            if let Some(key) = one.path.file_name().and_then(FileKey::of) {
                *wanted.entry(key).or_default() += 1;
            }
        }
    }
    for one in &mut classified {
        let Kind::Resource(resource_type) = one.kind else {
            continue;
        };
        let contested = one
            .path
            .file_name()
            .and_then(FileKey::of)
            .and_then(|key| wanted.get(&key).copied())
            .is_some_and(|count| count > 1);
        if contested {
            one.kind = Kind::Ambiguous(resource_type);
        }
    }
    classified
}

/// The paths of everything a panel would open with selected.
///
/// The list [`Plan::of`](crate::Plan::of) takes, before anybody corrects it.
pub fn selected(classified: &[Classified]) -> Vec<PathBuf> {
    classified
        .iter()
        .filter(|one| one.kind.starts_selected())
        .map(|one| one.path.clone())
        .collect()
}

/// What one file is, from its path alone.
fn kind_of(path: &Path) -> Kind {
    if is_unpacking_leftover(path) {
        return Kind::Ignored(Ignored::Unpacking);
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    match ResourceType::from_extension(extension) {
        ResourceType::Invalid => Kind::Ignored(Ignored::NotAResource),
        resource_type => Kind::Resource(resource_type),
    }
}

/// Whether a path is something an unpacker left rather than the mod's own.
///
/// Checked before the extension, because these take the extension of the file
/// they shadow: `._lbl_cardstand.tga` reads as a texture otherwise.
fn is_unpacking_leftover(path: &Path) -> bool {
    path.components().any(|part| {
        part.as_os_str()
            .to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case("__macosx") || name.starts_with("._"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paths as a payload walk would hand them over.
    fn payload(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// Engine formats are resources and everything else is not.
    ///
    /// The test is the resource type rather than a list kept here, so an
    /// extension the workspace learns to name becomes content without this
    /// being touched.
    #[test]
    fn a_resource_is_a_file_the_engine_could_load() {
        let files = payload(&[
            "appearance.2da",
            "n_bastila.tpc",
            "intro.bik",
            "readme.txt",
            "preview.jpg",
            "screenshot.png",
            "instructions.rtf",
            "deadeye_man.kmm",
        ]);
        let kinds: Vec<Kind> = classify(&files).into_iter().map(|one| one.kind).collect();

        assert_eq!(
            kinds,
            vec![
                Kind::Resource(ResourceType::TwoDa),
                Kind::Resource(ResourceType::Tpc),
                Kind::Resource(ResourceType::Bik),
                Kind::Ignored(Ignored::NotAResource),
                Kind::Ignored(Ignored::NotAResource),
                Kind::Ignored(Ignored::NotAResource),
                Kind::Ignored(Ignored::NotAResource),
                Kind::Ignored(Ignored::NotAResource),
            ]
        );
    }

    /// Unpacking leftovers are caught before their extension is looked at.
    ///
    /// They carry the extension of the file they shadow, so the resource test
    /// on its own calls them textures and installs them.
    #[test]
    fn archive_leftovers_are_not_content_despite_their_extension() {
        let files = payload(&[
            "__macosx/._lbl_cardstand.tga",
            "__MACOSX/green/._plc_pazaak.tga",
            "._n_bastila.tpc",
            "lbl_cardstand.tga",
        ]);
        let kinds: Vec<Kind> = classify(&files).into_iter().map(|one| one.kind).collect();

        assert_eq!(
            kinds,
            vec![
                Kind::Ignored(Ignored::Unpacking),
                Kind::Ignored(Ignored::Unpacking),
                Kind::Ignored(Ignored::Unpacking),
                Kind::Resource(ResourceType::Tga),
            ]
        );
    }

    /// Two resources under one name are both ambiguous, and neither is chosen.
    #[test]
    fn alternatives_are_marked_and_left_unselected() {
        let files = payload(&[
            "lbl_cardstand.tga",
            "green/lbl_cardstand.tga",
            "plc_pazaak.tga",
        ]);
        let classified = classify(&files);

        assert_eq!(
            classified[0].kind,
            Kind::Ambiguous(ResourceType::Tga),
            "{classified:?}"
        );
        assert_eq!(classified[1].kind, Kind::Ambiguous(ResourceType::Tga));
        assert_eq!(classified[2].kind, Kind::Resource(ResourceType::Tga));

        assert_eq!(
            selected(&classified),
            vec![PathBuf::from("plc_pazaak.tga")],
            "an alternative was chosen for the user"
        );
    }

    /// An ignored file does not make a resource ambiguous.
    ///
    /// A leftover shadows the very file it was written beside, so counting it
    /// would mark every shadowed resource as an alternative to its own junk.
    #[test]
    fn an_ignored_file_does_not_contend_for_a_destination() {
        let files = payload(&["lbl_cardstand.tga", "__macosx/lbl_cardstand.tga"]);
        let classified = classify(&files);

        assert_eq!(
            classified[0].kind,
            Kind::Resource(ResourceType::Tga),
            "junk beside a file made the file look like an alternative"
        );
        assert_eq!(selected(&classified).len(), 1);
    }

    /// Case does not hide an alternative.
    #[test]
    fn alternatives_differing_only_by_case_are_still_alternatives() {
        let files = payload(&["one/Appearance.2da", "two/appearance.2da"]);
        let classified = classify(&files);

        assert!(
            classified
                .iter()
                .all(|one| matches!(one.kind, Kind::Ambiguous(_))),
            "{classified:?}"
        );
        assert!(selected(&classified).is_empty());
    }

    /// Nothing here reads a file.
    ///
    /// Classification runs over a payload before anybody has chosen anything,
    /// and a payload is measured in gigabytes.
    #[test]
    fn classifying_paths_that_do_not_exist_still_works() {
        let files = payload(&["/nowhere/at/all/appearance.2da", "/nowhere/readme.txt"]);
        let kinds: Vec<Kind> = classify(&files).into_iter().map(|one| one.kind).collect();

        assert_eq!(
            kinds,
            vec![
                Kind::Resource(ResourceType::TwoDa),
                Kind::Ignored(Ignored::NotAResource),
            ]
        );
    }
}
