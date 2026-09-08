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

use rakata_formats::GffPath;
use rakata_generics::SavedCreature;

use crate::app::dirty;
use crate::session::{DocumentId, SaveSession};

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

/// How many companion slots the engine writes, one per `npc.2da` row.
const SLOTS: usize = 9;

/// One row: an item, where it is, and where it lives in its file.
struct Row {
    /// What the item is called, out of the item itself.
    ///
    /// A saved item carries its own `LocalizedName` with the text the player
    /// saw, so no blueprint is looked up and no installation is needed. That
    /// text is what the save recorded the item as being called, which is what
    /// somebody identifying their own items wants, and it is there whether the
    /// talk table has since been modded or is missing entirely.
    name: String,
    /// The item's `Tag`, which is what identifies it in the save.
    ///
    /// Not `TemplateResRef`. A saved item does not carry one: the schema says
    /// so on the field itself, no saved entry in the corpus having the label,
    /// because the save serialises the item's whole state rather than a
    /// reference to the blueprint it came from.
    tag: String,
    at: Whereabouts,
    /// The file the item is in, and the element's address inside it.
    ///
    /// Carried so a row can say whether it has been edited. A list element is
    /// not an addressable value, so this names the element and the marker asks
    /// whether anything under it moved.
    source: DocumentId,
    element: GffPath,
}

/// Every item the save holds, wherever it sits.
///
/// Read through the documents rather than the mount. The mount describes the
/// save as it was opened and never re-reads, so a list built from it goes on
/// showing an item the raw tree removed and a user comes back here to check
/// their own edit and finds it did not happen.
///
/// A companion with no name reads as its slot, because a row saying "carried
/// by" and then nothing is worse than one naming a number the user can at
/// least match against the party panel.
fn rows(session: &mut SaveSession) -> Vec<Row> {
    let mut found = Vec::new();

    let stash = DocumentId::stash();
    if let Ok(document) = session.document(&stash) {
        if let Ok(inventory) = document.view::<rakata_save::inventory::Inv>() {
            found.extend(inventory.items.iter().enumerate().map(|(index, item)| Row {
                name: called(item),
                tag: item.tag.clone(),
                at: Whereabouts::Stash,
                source: stash.clone(),
                element: element_at("ItemList", index),
            }));
        }
    }

    for slot in 0..SLOTS {
        let Some(id) = DocumentId::companion(slot) else {
            continue;
        };
        let Ok(document) = session.document(&id) else {
            continue;
        };
        let creature = SavedCreature::read_element(&document.gff().root);
        let who = if creature.tag.is_empty() {
            format!("companion {slot}")
        } else {
            creature.tag.clone()
        };
        found.extend(
            creature
                .equipment
                .iter()
                .enumerate()
                .map(|(index, item)| Row {
                    name: called(item),
                    tag: item.tag.clone(),
                    at: Whereabouts::EquippedOn(who.clone()),
                    source: id.clone(),
                    element: element_at("Equip_ItemList", index),
                }),
        );
        found.extend(
            creature
                .inventory
                .iter()
                .enumerate()
                .map(|(index, item)| Row {
                    name: called(item),
                    tag: item.tag.clone(),
                    at: Whereabouts::CarriedBy(who.clone()),
                    source: id.clone(),
                    element: element_at("ItemList", index),
                }),
        );
    }
    found
}

/// What an item is called, out of the item.
///
/// The inline text rather than the talk-table reference beside it. Both are
/// present on a saved item, and the inline copy is the name at the moment the
/// save was written, which is the one that identifies the thing the player is
/// looking at. The reference is shown only when there is no text to show, so
/// the column says something rather than nothing.
fn called(item: &rakata_generics::SavedItem) -> String {
    let inline = item
        .localized_name
        .substrings
        .iter()
        .find(|substring| substring.language_id() == 0)
        .or_else(|| item.localized_name.substrings.first());
    match inline {
        Some(substring) if !substring.text.is_empty() => substring.text.clone(),
        _ if item.localized_name.string_ref != rakata_core::StrRef::invalid() => {
            format!("talk table entry {}", item.localized_name.string_ref)
        }
        _ => String::new(),
    }
}

/// One list element's address.
///
/// Built from a literal and an index, so the parse cannot fail on anything a
/// user can reach.
fn element_at(list: &str, index: usize) -> GffPath {
    format!("{list}[{index}]")
        .parse()
        .expect("a literal label and an index")
}

/// Draws the panel.
pub(super) fn render(ui: &mut Ui, session: &mut SaveSession, filter: &mut String) {
    let rows = rows(session);

    ui.horizontal(|ui| {
        crate::app::widgets::find_bar(ui, filter);
    });

    // Opening the stash document is what makes this panel's file part of the
    // session, and it is how an edit here will reach a commit. Reported rather
    // than swallowed: a save with no stash is ordinary, one whose stash will
    // not read is not.
    match session.document(&DocumentId::stash()) {
        Ok(_) => {}
        Err(error) => {
            crate::app::widgets::problem(ui, &error);
        }
    }
    ui.separator();

    if rows.is_empty() {
        ui.label("The party carries nothing.");
        return;
    }

    // Answered before the list is drawn, because asking per row would want the
    // session while the rows are being read out of it. Parallel to `rows`
    // rather than a set of addresses, since `ItemList[0]` names an item in the
    // stash and a different one on every companion.
    let edited: Vec<bool> = rows
        .iter()
        .map(|row| {
            session
                .document(&row.source)
                .is_ok_and(|document| dirty::under(document, &row.element))
        })
        .collect();

    let needle = filter.to_ascii_lowercase();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("inventory-items")
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Item");
                    ui.label("Identifier");
                    ui.label("Where");
                    ui.label("");
                    ui.end_row();

                    for (index, row) in rows.iter().enumerate() {
                        if !needle.is_empty()
                            && !row.name.to_ascii_lowercase().contains(&needle)
                            && !row.tag.to_ascii_lowercase().contains(&needle)
                            && !row.at.describe().to_ascii_lowercase().contains(&needle)
                        {
                            continue;
                        }
                        // The name is what the save recorded and the tag is what
                        // identifies the item, so the tag keeps its own column
                        // rather than being replaced by whatever the name reads
                        // as. An item with neither says so rather than drawing
                        // an empty row.
                        if row.name.is_empty() {
                            ui.weak("--");
                        } else {
                            ui.label(&row.name);
                        }
                        ui.monospace(&row.tag);
                        ui.label(row.at.describe());
                        // Nothing here is editable, so the mark is about work
                        // done elsewhere: an item the raw tree changed shows as
                        // changed in the panel a user comes back to to check.
                        if edited[index] {
                            crate::app::widgets::dirty_marker(ui);
                        } else {
                            ui.label("");
                        }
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
    /// with no stash at all.
    #[test]
    fn the_stash_opens_from_inside_the_archive() {
        let mut session = session("000008 - Game7");
        let document = session
            .document(&DocumentId::stash())
            .expect("the stash opens");
        assert!(
            document.gff().root.field("ItemList").is_some(),
            "what opened is not a stash"
        );

        // The same resource under a different spelling is the same document,
        // so a panel cannot accidentally hold two of one file.
        let shouting =
            DocumentId::Session(rakata_core::ResRef::new("inventory").expect("a resref"));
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

        let document = session
            .document(&DocumentId::stash())
            .expect("the stash opens");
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
        let reopened = session
            .document(&DocumentId::stash())
            .expect("the stash reopens");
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

    /// Every row names its item and identifies it.
    ///
    /// The panel drew neither for a while. It looked the item's blueprint up in
    /// the installation by `TemplateResRef`, and a saved item carries no such
    /// label: the save serialises the item's whole state instead, so the
    /// identifier column was blank and the name resolved to nothing. Both are
    /// in the item, which is why this needs no installation to pass.
    #[test]
    fn every_row_names_its_item_and_identifies_it() {
        let mut checked = 0;
        for slot in [
            "000000 - QUICKSAVE",
            "000001 - AUTOSAVE",
            "000007 - Game6",
            "000008 - Game7",
        ] {
            let mut session = session(slot);
            let rows = rows(&mut session);
            assert!(!rows.is_empty(), "{slot} carries no items");
            for row in &rows {
                assert!(!row.tag.is_empty(), "{slot}: an item has no identifier");
                assert!(!row.name.is_empty(), "{slot}: an item has no name");
                checked += 1;
            }
        }
        assert!(
            checked > 300,
            "only {checked} items, too few to have read the corpus"
        );
    }

    /// The list follows an edit made somewhere else.
    ///
    /// Nothing here is editable, so every change this panel shows was made in
    /// another one. Built from the mount it could not see them: the mount
    /// describes the save as it was opened and never re-reads, so an item
    /// removed in the raw tree stayed on this list and a user checking their
    /// own edit found it had not happened.
    #[test]
    fn an_item_removed_elsewhere_leaves_the_list() {
        let mut session = session("000008 - Game7");
        let before = rows(&mut session).len();

        session
            .document(&DocumentId::stash())
            .expect("the stash opens")
            .remove_at(&element_at("ItemList", 0))
            .expect("an item goes");

        assert_eq!(
            rows(&mut session).len(),
            before - 1,
            "the list is built from the mount, so it did not see the removal"
        );
    }

    /// An item edited elsewhere is marked, and its neighbours are not.
    #[test]
    fn an_edited_item_is_the_one_marked() {
        let mut session = session("000008 - Game7");
        let at = element_at("ItemList", 1);

        let document = session.document(&DocumentId::stash()).expect("the stash");
        let stack: u16 = document
            .get_as("ItemList[1].StackSize")
            .expect("a stash item carries a stack size");
        document
            .set("ItemList[1].StackSize", stack.wrapping_add(1))
            .expect("the address resolves");

        let document = session.document(&DocumentId::stash()).expect("the stash");
        assert!(dirty::under(document, &at), "the edited item is unmarked");
        assert!(
            !dirty::under(document, &element_at("ItemList", 0)),
            "its neighbour was marked too"
        );
    }

    /// Every item the save holds appears once, with where it is.
    ///
    /// The join is the panel's reason to exist, so it is asserted against the
    /// three lists it draws from rather than against a total.
    #[test]
    fn every_item_is_placed_somewhere() {
        let mut session = session("000008 - Game7");
        let rows = rows(&mut session);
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
