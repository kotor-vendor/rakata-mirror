//! Every item the party has, and where each one actually is.
//!
//! # The thing neither reference editor does
//!
//! They show you the shared stash, and they show you a character's equipment,
//! and neither tells you that the item you are hunting for is on Mission's
//! belt. So a player searching for a lightsabre they know they own finds the
//! stash does not have it and concludes it is gone.
//!
//! Every row here says where its item is. Stash, carried by somebody, or
//! equipped on them. All three are lists of the same type, so this is a join
//! rather than a feature: nothing had to be parsed that was not already read.
//!
//! # The stash is a resource inside the archive
//!
//! Unlike every panel before it, this one edits something stored in
//! `SAVEGAME.sav` rather than a loose file beside it. Nothing changes about how
//! it is edited: the session hands back a document either way and the commit
//! knows which of the two it is writing.

use egui::Ui;

use rakata_core::{ResRef, ResourceType};
use rakata_extract::InstallContent;

use crate::app::decorate::Names;
use crate::session::{DocumentId, SaveSession};

/// The party's shared stash, filed under its own name in the archive.
///
/// Under the generic resource type rather than one of its own, which is why the
/// session addresses the flat set by name.
fn stash() -> DocumentId {
    DocumentId::Session(ResRef::new("INVENTORY").expect("a name this short is a resref"))
}

/// Where one item is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Whereabouts {
    /// In the party's shared stash.
    Stash,
    /// Carried by a companion, but not worn.
    CarriedBy(String),
    /// Worn or wielded by a companion.
    EquippedOn(String),
}

impl Whereabouts {
    /// How it reads in a row.
    fn describe(&self) -> String {
        match self {
            Self::Stash => "stash".to_owned(),
            Self::CarriedBy(who) => format!("carried by {who}"),
            Self::EquippedOn(who) => format!("equipped on {who}"),
        }
    }
}

/// One row: an item, and where it is.
struct Row {
    resref: ResRef,
    at: Whereabouts,
}

/// Every item the save holds, wherever it sits.
///
/// Built from what the mount already decoded. A companion with no name reads as
/// its slot, because a row saying "carried by" and then nothing is worse than
/// one naming a number the user can at least match against the party panel.
fn rows(session: &SaveSession) -> Vec<Row> {
    let mut found = Vec::new();
    if let Some(stash) = session.save().stash() {
        found.extend(stash.items.iter().map(|item| Row {
            resref: item.template_resref,
            at: Whereabouts::Stash,
        }));
    }
    for (slot, creature) in session.save().companions() {
        let who = if creature.tag.is_empty() {
            format!("companion {slot}")
        } else {
            creature.tag.clone()
        };
        found.extend(creature.equipment.iter().map(|item| Row {
            resref: item.template_resref,
            at: Whereabouts::EquippedOn(who.clone()),
        }));
        found.extend(creature.inventory.iter().map(|item| Row {
            resref: item.template_resref,
            at: Whereabouts::CarriedBy(who.clone()),
        }));
    }
    found
}

/// Draws the panel.
pub(super) fn render(
    ui: &mut Ui,
    session: &mut SaveSession,
    names: &mut Names,
    filter: &mut String,
) {
    let rows = rows(session);

    ui.horizontal(|ui| {
        ui.label("Find");
        ui.text_edit_singleline(filter);
        if !filter.is_empty() && ui.button("clear").clicked() {
            filter.clear();
        }
    });

    // Opening the stash document is what makes this panel's file part of the
    // session, and it is how an edit here will reach a commit. Reported rather
    // than swallowed: a save with no stash is ordinary, one whose stash will
    // not read is not.
    match session.document(&stash()) {
        Ok(_) => {}
        Err(error) => {
            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), error.to_string());
        }
    }
    ui.separator();

    if rows.is_empty() {
        ui.label("The party carries nothing.");
        return;
    }

    let needle = filter.to_ascii_lowercase();
    // One content source for the whole list. It owns the talk table every name
    // resolves through, and building one per row would read `dialog.tlk` once
    // per item the save carries.
    let mut content = InstallContent::new(session.save().vfs());
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("inventory-items")
                .num_columns(3)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Item");
                    ui.label("Identifier");
                    ui.label("Where");
                    ui.end_row();

                    for row in &rows {
                        let shown = row.resref.to_string();
                        if !needle.is_empty()
                            && !shown.to_ascii_lowercase().contains(&needle)
                            && !row.at.describe().to_ascii_lowercase().contains(&needle)
                        {
                            continue;
                        }
                        // The name is decoration and the identifier is the
                        // truth, so the identifier keeps its own column rather
                        // than being replaced by whatever resolved. An item's
                        // name lives under `LocalizedName` in its blueprint,
                        // which is a fact about items rather than about
                        // resolution, so the label is named here.
                        let decoration = names.of(
                            &mut content,
                            row.resref,
                            ResourceType::Uti.into(),
                            "LocalizedName",
                        );
                        // A flagged identifier is the finding this column
                        // exists for: an item the installation does not have
                        // is what a modded save opened against vanilla looks
                        // like, and it must not render as merely unnamed.
                        let flagged = decoration.is_flagged();
                        let why = decoration.why();
                        let shown_name = decoration.name().map(str::to_owned);
                        let cell = match shown_name {
                            Some(name) if flagged => {
                                ui.colored_label(egui::Color32::from_rgb(0xC0, 0x90, 0x30), name)
                            }
                            Some(name) => ui.label(name),
                            None if flagged => {
                                ui.colored_label(egui::Color32::from_rgb(0xC0, 0x90, 0x30), "?")
                            }
                            None => ui.weak("--"),
                        };
                        if let Some(why) = why {
                            cell.on_hover_text(why);
                        }
                        ui.monospace(&shown);
                        ui.label(row.at.describe());
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn session(slot: &str) -> SaveSession {
        SaveSession::open(PathBuf::from(FIXTURES).join(slot), GameVfs::new())
            .expect("the fixture mounts")
    }

    /// A resource inside the archive opens as a document, which is the step
    /// nothing before this panel took.
    ///
    /// The stash is filed under the generic resource type, so a lookup by type
    /// would miss it and a lookup by name has to be case-insensitive. Both are
    /// asserted rather than assumed, because either failing looks like a save
    /// that simply has no stash.
    #[test]
    fn the_stash_opens_from_inside_the_archive() {
        let mut session = session("000008 - Game7");
        let document = session.document(&stash()).expect("the stash opens");
        assert!(
            document.gff().root.field("ItemList").is_some(),
            "what opened is not a stash"
        );

        // The same resource under a different spelling is the same document,
        // so a panel cannot accidentally hold two of one file.
        let shouting = DocumentId::Session(ResRef::new("inventory").expect("a resref"));
        session.document(&shouting).expect("the same stash");
        assert_eq!(
            session.edited().count(),
            0,
            "opening is not editing, whichever spelling asked"
        );
    }

    /// An edit to a resource in the archive survives a commit, which is the
    /// half of the write path no sidecar exercises.
    ///
    /// A sidecar commit renames a file. This one rebuilds the archive around
    /// the replaced entry, and every other entry has to come through untouched.
    #[test]
    fn an_edit_inside_the_archive_survives_a_commit() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let folder = temp.path().join("000008 - Game7");
        std::fs::create_dir_all(&folder).expect("create the slot");
        for entry in std::fs::read_dir(PathBuf::from(FIXTURES).join("000008 - Game7"))
            .expect("read the fixture")
            .flatten()
        {
            std::fs::copy(entry.path(), folder.join(entry.file_name())).expect("copy");
        }

        let mut session = SaveSession::open(&folder, GameVfs::new()).expect("the fixture mounts");
        let before_items = session.save().stash().expect("a stash").items.len();
        let modules_before: usize = session.save().modules().count();

        let document = session.document(&stash()).expect("the stash opens");
        // Read first and then move it. Setting a literal risks writing the
        // value the field already holds, which the document prunes, and the
        // test would then be asserting against a commit that correctly did
        // nothing.
        let at = "ItemList[0].StackSize";
        let stack: u16 = document
            .get_as(at)
            .expect("a stash item carries a stack size");
        document
            .set(at, stack.wrapping_add(1))
            .expect("the address resolves");
        assert!(document.is_edited(), "the edit was pruned as a no-op");

        let replaced = session.commit().expect("the commit lands");
        assert_eq!(
            replaced.len(),
            1,
            "an archive edit replaced more than the archive"
        );

        // The arrival check, and the one that makes this about the archive.
        // Reopening reads through the rebuilt `SAVEGAME.sav`, so the edited
        // value being there is what says the entry was replaced inside it
        // rather than written somewhere the engine would not look.
        let reopened = session.document(&stash()).expect("the stash reopens");
        assert_eq!(
            reopened
                .get_as::<u16>(at)
                .expect("the address still resolves"),
            stack.wrapping_add(1),
            "the edit is not in the archive the save was rebuilt around"
        );
        assert!(
            reopened.changes().is_empty(),
            "a stale baseline survived the commit"
        );

        // And nothing else moved: the stash is still a stash and every
        // module's state came through the rebuild.
        let stash_after = session.save().stash().expect("a stash after the commit");
        assert_eq!(stash_after.items.len(), before_items, "items were lost");
        assert_eq!(
            session.save().modules().count(),
            modules_before,
            "rebuilding around one entry dropped a module"
        );
        assert!(
            !session.save().is_damaged(),
            "{:?}",
            session.save().defects()
        );
    }

    /// Every item the save holds appears once, with where it is.
    ///
    /// The join is the panel's reason to exist, so it is asserted against the
    /// three lists it draws from rather than against a total.
    #[test]
    fn every_item_is_placed_somewhere() {
        let session = session("000008 - Game7");
        let rows = rows(&session);
        assert!(!rows.is_empty(), "the fixture carries items");

        let stashed = session.save().stash().map_or(0, |inv| inv.items.len());
        let carried: usize = session
            .save()
            .companions()
            .map(|(_, creature)| creature.equipment.len() + creature.inventory.len())
            .sum();
        assert_eq!(
            rows.len(),
            stashed + carried,
            "an item was counted twice or dropped"
        );

        // And the whereabouts is not uniformly one thing, or the join is not
        // joining.
        let in_stash = rows
            .iter()
            .filter(|row| row.at == Whereabouts::Stash)
            .count();
        assert_eq!(in_stash, stashed);
        assert!(
            rows.len() > in_stash,
            "no item is on a companion, so the cross-reference went untested"
        );
    }
}
