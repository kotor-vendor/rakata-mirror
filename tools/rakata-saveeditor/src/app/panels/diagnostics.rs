//! What is wrong with this save, kept in two kinds that never merge.
//!
//! # Structural, and rules, and why the line matters
//!
//! **Structural** is a fact about the file: something did not unpack, did not
//! parse, or is not the file it claims to be. The remedy is a backup or
//! accepting the loss, and no edit fixes it.
//!
//! **Rules** is a judgement about content: a value the engine will read and
//! dislike. The remedy is an edit.
//!
//! Merged into one list, "the archive is truncated" sorts next to "this field
//! holds an unusual value", and a user cannot tell which of the two they are
//! looking at. Keeping them apart is the whole design of this panel, so the
//! rules half is present and empty rather than absent: an empty section says
//! nobody has checked, and a missing one says nothing at all.
//!
//! # Five places damage is reported from
//!
//! The library reports per resource rather than per save, because which one
//! failed decides whether a caller can carry on. That means no single call
//! answers "is this save alright", and a panel reading one of them would be
//! quietly blind to the other four.

use egui::Ui;

use crate::saveflow;
use crate::session::SaveSession;

/// One thing that is wrong, and what kind of wrong it is.
struct Finding {
    /// Where it came from, which is also how a user should read it.
    origin: &'static str,
    /// What is wrong.
    what: String,
}

/// Everything structurally wrong with the save, from every source that reports.
///
/// Gathered in one place so a source added later is added here rather than
/// forgotten: the panel below draws whatever this returns.
fn structural(session: &SaveSession) -> Vec<Finding> {
    let save = session.save();
    let mut found = Vec::new();

    // The folder, read without opening the archive.
    for defect in &save.slot().defects {
        found.push(Finding {
            origin: "folder",
            what: defect.to_string(),
        });
    }
    if save.slot().corrupt_marker {
        found.push(Finding {
            origin: "folder",
            what: "the engine left a CORRUPT.res here, so an unpack failed part way".to_owned(),
        });
    }

    // The sidecars and the flat session resources.
    for defect in save.defects() {
        found.push(Finding {
            origin: "resource",
            what: defect.to_string(),
        });
    }

    // Entries the archive index could not read.
    for entry in save.archive().defects() {
        found.push(Finding {
            origin: "archive",
            what: format!("`{}` could not be read out of the archive", entry.resref),
        });
    }

    // Whole modules whose nested archive would not index.
    for defect in save.archive().module_defects() {
        found.push(Finding {
            origin: "module",
            what: format!(
                "`{}`'s saved state could not be indexed: {}",
                defect.module, defect.source
            ),
        });
    }

    found
}

/// Draws the panel.
pub(super) fn render(ui: &mut Ui, session: &SaveSession) {
    ui.heading("Structural");
    ui.label("Whether this save is intact. No edit fixes any of these.");
    ui.separator();

    let findings = structural(session);
    if findings.is_empty() {
        ui.label("This save unpacked cleanly and every resource in it read.");
    } else {
        egui::Grid::new("diagnostics-structural")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for finding in &findings {
                    ui.monospace(finding.origin);
                    ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), &finding.what);
                    ui.end_row();
                }
            });
    }

    // Not damage, and not nothing: a temp from a write that did not finish.
    let leftovers = saveflow::leftovers(session);
    if !leftovers.is_empty() {
        ui.separator();
        ui.label(
            "This folder holds temporary files from a save that did not finish. \
             They are inert, and the save flow offers to delete them.",
        );
        for path in &leftovers {
            ui.monospace(
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
        }
    }

    ui.add_space(12.0);
    ui.heading("Rules");
    ui.label(
        "Whether this save breaks a rule the engine cares about. Nothing checks \
         that yet, so this is empty rather than clean.",
    );
    ui.separator();
    ui.weak("No rule checks run against a save yet.");
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn scratch(slot: &str) -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let folder = temp.path().join(slot);
        std::fs::create_dir_all(&folder).expect("create the slot");
        for entry in std::fs::read_dir(PathBuf::from(FIXTURES).join(slot))
            .expect("read the fixture")
            .flatten()
        {
            std::fs::copy(entry.path(), folder.join(entry.file_name())).expect("copy");
        }
        (temp, folder)
    }

    fn open(folder: &PathBuf) -> SaveSession {
        SaveSession::open(folder, GameVfs::new()).expect("the fixture mounts")
    }

    /// An intact save reports nothing, so a finding means something.
    #[test]
    fn a_clean_save_has_nothing_to_report() {
        for slot in [
            "000000 - QUICKSAVE",
            "000001 - AUTOSAVE",
            "000007 - Game6",
            "000008 - Game7",
        ] {
            let (_temp, folder) = scratch(slot);
            let session = open(&folder);
            let findings = structural(&session);
            assert!(
                findings.is_empty(),
                "{slot}: {:?}",
                findings.iter().map(|f| &f.what).collect::<Vec<_>>()
            );
        }
    }

    /// Each source is reported under its own origin, and one source failing
    /// does not stand in for the others.
    ///
    /// The panel reads five places. A version reading fewer would still look
    /// right on a save damaged in the one place it happened to check.
    #[test]
    fn damage_is_attributed_to_the_source_that_found_it() {
        let (_temp, folder) = scratch("000000 - QUICKSAVE");

        // The engine's own marker, which the folder-level read finds.
        std::fs::write(folder.join("CORRUPT.res"), b"an unpack failed").expect("write");
        // A sidecar that is not the file it claims to be, which the resource
        // read finds.
        std::fs::copy(folder.join("PARTYTABLE.res"), folder.join("GLOBALVARS.res"))
            .expect("swap them");

        let session = open(&folder);
        let findings = structural(&session);
        let origins: Vec<&str> = findings.iter().map(|f| f.origin).collect();

        assert!(
            origins.contains(&"folder"),
            "the marker was not reported: {origins:?}"
        );
        assert!(
            origins.contains(&"resource"),
            "the wrong-file sidecar was not reported: {origins:?}"
        );
        assert!(
            findings.iter().any(|f| f.what.contains("GLOBALVARS.res")),
            "the finding does not say which file"
        );
    }

    /// A leftover is surfaced here as well as in the save flow, and is not
    /// counted as damage: the save is intact and a previous write was not.
    #[test]
    fn a_leftover_is_not_reported_as_damage() {
        let (_temp, folder) = scratch("000000 - QUICKSAVE");
        std::fs::write(folder.join("savenfo.res.rakata-new"), b"unfinished").expect("write");

        let session = open(&folder);
        assert!(
            structural(&session).is_empty(),
            "a failed write was counted as a damaged save"
        );
        assert_eq!(saveflow::leftovers(&session).len(), 1);
    }
}
