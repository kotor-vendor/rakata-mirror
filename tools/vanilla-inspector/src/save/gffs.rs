//! Walks every GFF a directory of saves holds, flat and nested alike.
//!
//! A save's resources live at two depths. The session-level ones sit in the
//! outer `SAVEGAME.sav` archive, and each visited module carries its own
//! nested archive with that module's own copy of its area state. A `FAC` is at
//! the top level while the `GIT` and `IFO` that go with it are one archive
//! down, so a walk that stops at the outer archive sees a fraction of what a
//! save contains.
//!
//! Streamed through a callback rather than collected. The save corpus runs to
//! hundreds of megabytes of GFF content, which is fine to parse one file at a
//! time and not fine to hold at once.

use std::path::Path;

use rakata_core::{ResRef, ResourceType, ResourceTypeCode};
use rakata_extract::SaveSource;

/// Calls `visit` for every GFF in every save under `dir`.
///
/// `kind` filters to one resource type when given. The filter is applied
/// against the archive index before anything is read, so restricting to one
/// type costs an index walk rather than a parse of everything.
///
/// Unreadable saves and unresolvable entries are skipped rather than reported.
/// A corpus sweep is a measurement over what is there, and one corrupt folder
/// in a hundred should not decide whether the measurement happens.
pub fn for_each(
    dir: &Path,
    kind: Option<ResourceType>,
    mut visit: impl FnMut(ResRef, ResourceType, &[u8]),
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        eprintln!("Cannot read save directory: {}", dir.display());
        std::process::exit(1);
    };
    let mut folders: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    folders.sort();

    for folder in folders {
        let archive = folder.join("SAVEGAME.sav");
        if !archive.is_file() {
            continue;
        }
        let Ok(save) = SaveSource::open(&archive) else {
            continue;
        };

        let wanted = |code: ResourceTypeCode| match (code.known_type(), kind) {
            (Some(found), None) => Some(found),
            (Some(found), Some(only)) if found == only => Some(found),
            _ => None,
        };

        let flat: Vec<(ResRef, ResourceTypeCode)> = save
            .archive()
            .entries()
            .iter()
            .filter(|entry| wanted(entry.resource_type).is_some())
            .map(|entry| (entry.resref, entry.resource_type))
            .collect();
        for (resref, code) in flat {
            if let (Some(found), Ok(Some(bytes))) = (wanted(code), save.resolve(&resref, code)) {
                visit(resref, found, &bytes);
            }
        }

        let modules: Vec<ResRef> = save.modules().copied().collect();
        for module in modules {
            let Some(nested) = save.module(&module) else {
                continue;
            };
            let inner: Vec<(ResRef, ResourceTypeCode)> = nested
                .entries()
                .iter()
                .filter(|entry| wanted(entry.resource_type).is_some())
                .map(|entry| (entry.resref, entry.resource_type))
                .collect();
            for (resref, code) in inner {
                if let (Some(found), Ok(Some(bytes))) =
                    (wanted(code), nested.resolve(&resref, code))
                {
                    visit(resref, found, &bytes);
                }
            }
        }
    }
}
