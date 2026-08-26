//! The tree, as it is in the file.
//!
//! # Why an editor with typed panels ships a tree at all
//!
//! Because the tool it has to replace is one. A KSE user's model of a save is
//! a tree of labelled values, and asking them to give that up on the first day
//! is asking them not to switch. This is that tree over the same document every
//! typed panel edits, so a change made here shows up in the review pane
//! identically to one made on a panel: the change map does not care which
//! called `set`.
//!
//! It is not the default view. A tree is where you go when the panel does not
//! have the field, which is a real and frequent case and not the ordinary one.
//!
//! # Only the rows on screen are built
//!
//! A late-game module's dynamic state runs to tens of thousands of nodes.
//! Nothing here builds a widget per node: the visible rows are flattened once
//! per frame and the scroll area is told how many there are, so the cost tracks
//! the window rather than the file.

use std::collections::BTreeSet;

use egui::Ui;

use rakata_formats::{GffDocument, GffPath, GffPathSegment, GffValue};

use crate::app::dirty;
use crate::session::{DocumentId, SaveSession};

/// One line of the tree as drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    /// Where it is, which is also the address an edit uses.
    pub path: GffPath,
    /// How far to indent it.
    pub depth: usize,
    /// What the label reads as: the field's own name, or an index.
    pub label: String,
    /// Whether it has anything under it.
    pub expandable: bool,
}

/// Whether a value has anything beneath it worth expanding into.
fn expandable(value: &GffValue) -> bool {
    match value {
        GffValue::Struct(nested) => !nested.fields.is_empty(),
        GffValue::List(elements) => !elements.is_empty(),
        _ => false,
    }
}

/// The label a path's last segment reads as.
fn label_of(path: &GffPath) -> String {
    match path.segments().last() {
        Some(GffPathSegment::Field(label)) => label.as_str().to_owned(),
        Some(GffPathSegment::Index(at)) => format!("[{at}]"),
        None => String::new(),
    }
}

/// The rows a tree shows, given what is collapsed and what is being searched
/// for.
///
/// The walk yields the whole tree in file order; this drops what a collapsed
/// ancestor hides. Kept apart from the drawing because it is the part that can
/// be wrong in a way nobody would see: a row under a collapsed node still
/// rendering, or a collapsed node swallowing its own siblings.
///
/// A find narrows to matching rows and every ancestor of one, so a hit deep in
/// a collapsed subtree is still reachable rather than filtered into nothing.
pub(super) fn rows(document: &GffDocument, collapsed: &BTreeSet<GffPath>, find: &str) -> Vec<Row> {
    let needle = find.to_ascii_lowercase();
    let mut found = Vec::new();

    for (path, value) in document.gff().root.walk() {
        // A path is hidden when any proper ancestor of it is collapsed. The
        // walk is in tree order, so the ancestors have already gone past, but
        // testing the set directly is simpler than tracking a prefix and is
        // what makes an expand or collapse take effect on the next frame with
        // no state to keep in step.
        let hidden = collapsed
            .iter()
            .any(|shut| path != *shut && path.segments().starts_with(shut.segments()));
        if hidden {
            continue;
        }
        if !needle.is_empty() && !matches_here(document, &path, value, &needle) {
            continue;
        }
        found.push(Row {
            depth: path.segments().len().saturating_sub(1),
            label: label_of(&path),
            expandable: expandable(value),
            path,
        });
    }
    found
}

/// Whether a row matches a find, itself or through something under it.
///
/// A container matching only through a descendant still shows, or a hit inside
/// it would have nowhere to hang.
fn matches_here(document: &GffDocument, path: &GffPath, value: &GffValue, needle: &str) -> bool {
    if label_of(path).to_ascii_lowercase().contains(needle)
        || render(value).to_ascii_lowercase().contains(needle)
    {
        return true;
    }
    expandable(value)
        && document.gff().root.walk().any(|(under, value)| {
            under.segments().starts_with(path.segments())
                && (label_of(&under).to_ascii_lowercase().contains(needle)
                    || render(value).to_ascii_lowercase().contains(needle))
        })
}

/// A value as one line.
fn render(value: &GffValue) -> String {
    match value {
        GffValue::Struct(nested) => format!("struct, {} fields", nested.fields.len()),
        GffValue::List(elements) => format!("list, {} elements", elements.len()),
        other => crate::app::review::render_value(other),
    }
}

/// Draws the tree.
pub(super) fn render_panel(
    ui: &mut Ui,
    session: &mut SaveSession,
    state: &mut RawState,
) -> Option<(GffPath, GffValue)> {
    let Some(id) = state.showing.clone() else {
        ui.label("Pick a file to open its tree.");
        return None;
    };
    let Ok(document) = session.document(&id) else {
        ui.label("That file could not be opened.");
        return None;
    };

    ui.horizontal(|ui| {
        ui.label("Find");
        ui.text_edit_singleline(&mut state.find);
        if !state.find.is_empty() && ui.button("clear").clicked() {
            state.find.clear();
        }
    });
    ui.separator();

    let rows = rows(document, &state.collapsed, &state.find);
    if rows.is_empty() {
        ui.label("Nothing here matches that.");
        return None;
    }

    let mut toggled: Option<GffPath> = None;
    let line = ui.text_style_height(&egui::TextStyle::Monospace) + 6.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, line, rows.len(), |ui, visible| {
            for row in &rows[visible] {
                ui.horizontal(|ui| {
                    // Through a narrow integer rather than a cast. A tree
                    // deep enough to overflow it would be unreadable long
                    // before, so clamping is the honest floor.
                    let steps = u16::try_from(row.depth).unwrap_or(u16::MAX);
                    ui.add_space(f32::from(steps) * 14.0);
                    if row.expandable {
                        let shut = state.collapsed.contains(&row.path);
                        if ui.small_button(if shut { "+" } else { "-" }).clicked() {
                            toggled = Some(row.path.clone());
                        }
                    } else {
                        ui.add_space(20.0);
                    }
                    // A container carries the mark of anything under it, or a
                    // change inside a collapsed node would be invisible exactly
                    // when it matters most.
                    let marked = if row.expandable {
                        dirty::under(document, &row.path)
                    } else {
                        dirty::at(document, &row.path).is_some()
                    };
                    if marked {
                        ui.colored_label(egui::Color32::from_rgb(0xC0, 0x90, 0x30), "*");
                    }
                    ui.monospace(&row.label);
                    if let Ok(value) = document.get(&row.path.to_string()) {
                        ui.weak(render(value));
                    }
                });
            }
        });

    if let Some(path) = toggled {
        if !state.collapsed.remove(&path) {
            state.collapsed.insert(path);
        }
    }
    None
}

/// What the tree remembers between frames.
#[derive(Debug, Default)]
pub(crate) struct RawState {
    /// The file whose tree is shown.
    pub(crate) showing: Option<DocumentId>,
    /// Nodes the user has shut.
    pub(crate) collapsed: BTreeSet<GffPath>,
    /// The find box.
    pub(crate) find: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::str::FromStr as _;

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn document_of(slot: &str, name: &str) -> GffDocument {
        let mut session = SaveSession::open(PathBuf::from(FIXTURES).join(slot), GameVfs::new())
            .expect("the fixture mounts");
        session
            .document(&DocumentId::Sidecar(name.to_owned()))
            .expect("the sidecar opens")
            .clone()
    }

    fn path(text: &str) -> GffPath {
        GffPath::from_str(text).expect("an address")
    }

    /// Nothing collapsed shows every value the file holds, in file order.
    #[test]
    fn an_open_tree_is_the_whole_file() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let shown = rows(&document, &BTreeSet::new(), "");
        let walked = document.gff().root.walk().count();
        assert_eq!(shown.len(), walked, "the tree is not the file");
        assert!(walked > 50, "the fixture is too small to have tested this");

        // Depth is the address's own, so a field of the root sits at zero.
        assert_eq!(shown[0].depth, 0);
        assert!(shown.iter().any(|row| row.depth > 0), "nothing nested");
    }

    /// A collapsed node hides what is under it and nothing else.
    ///
    /// The two ways this goes wrong are silent: a row under a shut node still
    /// drawing, or a shut node swallowing the siblings that follow it.
    #[test]
    fn a_collapsed_node_hides_its_own_subtree_and_no_more() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let open = rows(&document, &BTreeSet::new(), "");

        let container = open
            .iter()
            .find(|row| row.expandable)
            .expect("the fixture nests")
            .path
            .clone();
        let under = open
            .iter()
            .filter(|row| {
                row.path != container && row.path.segments().starts_with(container.segments())
            })
            .count();
        assert!(under > 0, "the container chosen holds nothing");

        let mut shut = BTreeSet::new();
        shut.insert(container.clone());
        let closed = rows(&document, &shut, "");

        assert_eq!(closed.len(), open.len() - under, "the wrong rows went");
        assert!(
            closed.iter().any(|row| row.path == container),
            "the collapsed node hid itself"
        );
        assert!(
            !closed.iter().any(|row| row.path != container
                && row.path.segments().starts_with(container.segments())),
            "a descendant of a shut node is still drawn"
        );
    }

    /// A find keeps the rows that match and the containers they hang from.
    ///
    /// Filtering to matches alone would leave a hit at depth three with no
    /// ancestor above it, which reads as a flat list of orphans.
    #[test]
    fn a_find_keeps_the_path_to_each_hit() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let all = rows(&document, &BTreeSet::new(), "");
        let deep = all
            .iter()
            .find(|row| row.depth > 0 && !row.expandable)
            .expect("the fixture nests")
            .clone();

        let hits = rows(&document, &BTreeSet::new(), &deep.label);
        assert!(hits.len() < all.len(), "the find narrowed nothing");
        assert!(
            hits.iter().any(|row| row.path == deep.path),
            "the row searched for is not in its own results"
        );

        // Every hit's ancestors are present, so nothing dangles.
        for row in &hits {
            for taken in 1..row.path.segments().len() {
                let ancestor = GffPath::new(row.path.segments()[..taken].to_vec());
                // Only field-terminated prefixes are rows; an index prefix is
                // part of the row below it rather than a line of its own.
                if !matches!(ancestor.segments().last(), Some(GffPathSegment::Field(_))) {
                    continue;
                }
                assert!(
                    hits.iter().any(|candidate| candidate.path == ancestor),
                    "`{}` is shown without `{ancestor}` above it",
                    row.path
                );
            }
        }
    }

    /// A container carries the mark of a change under it, so an edit inside a
    /// shut node is still visible.
    #[test]
    fn a_shut_container_still_shows_that_something_under_it_changed() {
        let mut document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let at = path("JNL_Entries[0].JNL_State");
        let before = document.get(&at.to_string()).expect("a stage").clone();
        let GffValue::Int32(stage) = before else {
            unreachable!("a stage is an int")
        };
        document
            .set_at(&at, GffValue::Int32(stage.wrapping_add(1)))
            .expect("the address resolves");

        let container = path("JNL_Entries");
        assert!(
            dirty::under(&document, &container),
            "a change under the container did not mark it"
        );
        assert!(
            dirty::at(&document, &container).is_none(),
            "the container is not itself a changed field"
        );
    }
}
