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
//! # What each frame costs
//!
//! A late-game module's dynamic state runs to tens of thousands of nodes. The
//! scroll area is told how many rows there are and asks for the visible ones,
//! so widget construction tracks the window.
//!
//! Flattening the tree into rows reads the whole file, so it is done once and
//! kept, and rebuilt when the document, its revision or the collapse set
//! changes.

use std::collections::BTreeSet;

use egui::Ui;

use rakata_formats::gff::GffLabel;
use rakata_formats::schema::GffType;
use rakata_formats::{GffDocument, GffPath, GffPathSegment, GffStruct, GffValue};

use crate::app::dirty;
use crate::app::history::History;
use crate::app::schema;
use crate::app::schema::ElementIdChoice;
use crate::session::{DocumentId, SaveSession};

use crate::app::widgets::LANDED;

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
    /// What it is, which decides what can be added to it.
    ///
    /// Not the same question as `expandable`, and the difference is the case
    /// that matters: an empty list or struct has nothing under it and is
    /// exactly the one a user most wants to put something in.
    pub kind: RowKind,
}

/// What a row holds, as far as adding to it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowKind {
    /// A single value. Nothing goes inside it.
    Scalar,
    /// A struct, which takes named fields.
    Struct,
    /// A list, which takes elements.
    List,
    /// One element of a list.
    ///
    /// A struct as far as its contents go, and its own thing as far as the
    /// tree is concerned: it carries a struct id, which several formats give
    /// meaning to, and it is the only address a single element can be removed
    /// through.
    Element,
}

impl RowKind {
    /// What a value is.
    fn of(value: &GffValue) -> Self {
        match value {
            GffValue::Struct(_) => Self::Struct,
            GffValue::List(_) => Self::List,
            _ => Self::Scalar,
        }
    }
}

/// Whether a value has anything beneath it worth expanding into.
fn expandable(value: &GffValue) -> bool {
    match value {
        GffValue::Struct(nested) => !nested.fields.is_empty(),
        GffValue::List(elements) => !elements.is_empty(),
        _ => false,
    }
}

/// The element a list-element address names, if it names one.
///
/// `get_at` cannot answer this: an element is a `GffStruct` and there is no
/// `GffValue` in the tree standing for it. Wrapping it in one is a copy made
/// for the caller rather than a view of the tree, which is why this is a helper
/// here and not a method on the document.
fn element_value(document: &GffDocument, at: &GffPath) -> Option<GffValue> {
    let (Some(GffPathSegment::Index(index)), Some(list)) = (at.segments().last(), at.parent())
    else {
        return None;
    };
    match document.get_at(&list) {
        Ok(GffValue::List(elements)) => elements
            .get(*index)
            .map(|element| GffValue::Struct(Box::new(element.clone()))),
        _ => None,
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

/// The rows a tree shows, given what is collapsed.
///
/// The walk yields the whole tree in file order; this drops what a collapsed
/// ancestor hides. Kept apart from the drawing because it is the part that can
/// be wrong in a way nobody would see: a row under a collapsed node still
/// rendering, or a collapsed node swallowing its own siblings.
///
/// The find does not narrow this. Stepping between matches leaves the tree
/// whole, so a hit is read where it sits.
pub(super) fn rows(document: &GffDocument, collapsed: &BTreeSet<GffPath>) -> Vec<Row> {
    let mut found = Vec::new();
    let mut elements: BTreeSet<GffPath> = BTreeSet::new();

    for (path, value) in document.gff().root.walk() {
        // A list element gets a row of its own, and the walk cannot supply
        // one: it yields `&GffValue`, and an element is a `GffStruct` it
        // descends through rather than a value it yields. That is the same
        // fact `get_at` refuses an index-terminated address over.
        //
        // A row is a display concept, not the value model. This one shows the
        // struct id, hosts the delete affordance and gives collapse something
        // to group. The walk is in tree order, so an element's prefix first
        // appears immediately before its own first field.
        for taken in 1..path.segments().len() {
            if !matches!(path.segments()[taken - 1], GffPathSegment::Index(_)) {
                continue;
            }
            let element = GffPath::new(path.segments()[..taken].to_vec());
            if !elements.insert(element.clone()) {
                continue;
            }
            let hidden = collapsed
                .iter()
                .any(|shut| element != *shut && element.starts_with(shut));
            if hidden {
                continue;
            }
            found.push(Row {
                depth: element.segments().len().saturating_sub(1),
                label: label_of(&element),
                expandable: true,
                kind: RowKind::Element,
                path: element,
            });
        }

        // A path is hidden when any proper ancestor of it is collapsed. The
        // walk is in tree order, so the ancestors have already gone past, but
        // testing the set directly is simpler than tracking a prefix and is
        // what makes an expand or collapse take effect on the next frame with
        // no state to keep in step.
        let hidden = collapsed
            .iter()
            .any(|shut| path != *shut && path.starts_with(shut));
        if hidden {
            continue;
        }
        found.push(Row {
            depth: path.segments().len().saturating_sub(1),
            label: label_of(&path),
            expandable: expandable(value),
            kind: RowKind::of(value),
            path,
        });
    }
    found
}

/// Every address in the document matching `find`, in tree order.
///
/// Only the node that matches, not the containers above it. Stepping to a hit
/// expands what is above it.
fn matching(document: &GffDocument, find: &str) -> Vec<GffPath> {
    let needle = find.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    document
        .gff()
        .root
        .walk()
        .filter(|(path, value)| {
            label_of(path).to_ascii_lowercase().contains(&needle)
                || render(value).to_ascii_lowercase().contains(&needle)
        })
        .map(|(path, _)| path)
        .collect()
}

/// Every document in the save whose tree can be opened, grouped as a save is.
///
/// Three tiers, and the grouping is the save's own rather than a convenience:
/// loose sidecars beside the archive, resources stored flat inside it, and the
/// per-module state a visited module left behind. A user looking for "the
/// thing I changed in that area" is looking in the third, which is also the
/// largest and the one no typed panel models in full.
///
/// Only what parses as a GFF is listed. A save carries a screenshot and can
/// carry a `CORRUPT.res`, and offering a tree over either would open on an
/// error rather than on a tree.
fn openable(session: &SaveSession) -> Vec<(String, DocumentId)> {
    session
        .documents()
        .into_iter()
        .map(|id| {
            let kind = match &id {
                DocumentId::Sidecar(_) => "sidecar",
                DocumentId::Session(_) => "session",
                DocumentId::Module { .. } => "module",
            };
            (format!("{kind}  {id}"), id)
        })
        .collect()
}

/// Draws a value as something that can be changed, answering the new one.
///
/// # A field keeps the type it has
///
/// Every widget here writes back the variant it was given, because the
/// document refuses a write that would change a field's wire type. That is a
/// fact about the format rather than a restriction of this panel: an `Int16`
/// on disk is two bytes and the engine reads two bytes. Retyping a field is
/// removing it and adding one of the type wanted, which is a different action
/// and reads as one.
///
/// # What is not offered yet
///
/// `LocalizedString` carries a talk-table reference and a list of substrings,
/// so a one-line control would have to pick one of them to be. `Binary` is
/// where the globals blobs live, and a slot inside one has no address of its
/// own, which is why the Globals panel edits them through a named API rather
/// than as bytes. Both are shown and neither is editable here yet, rather than
/// being given a control that would edit the wrong thing.
fn editor(ui: &mut Ui, value: &GffValue) -> Option<GffValue> {
    /// A number, drawn in the width it is stored in.
    macro_rules! number {
        ($variant:ident, $held:expr) => {{
            let mut staged = $held;
            ui.add(egui::DragValue::new(&mut staged))
                .changed()
                .then(|| GffValue::$variant(staged))
        }};
    }

    match value {
        GffValue::UInt8(held) => number!(UInt8, *held),
        GffValue::Int8(held) => number!(Int8, *held),
        GffValue::UInt16(held) => number!(UInt16, *held),
        GffValue::Int16(held) => number!(Int16, *held),
        GffValue::UInt32(held) => number!(UInt32, *held),
        GffValue::Int32(held) => number!(Int32, *held),
        GffValue::UInt64(held) => number!(UInt64, *held),
        GffValue::Int64(held) => number!(Int64, *held),
        GffValue::Single(held) => number!(Single, *held),
        GffValue::Double(held) => number!(Double, *held),
        GffValue::String(held) => {
            let mut staged = held.clone();
            ui.text_edit_singleline(&mut staged)
                .changed()
                .then_some(GffValue::String(staged))
        }
        GffValue::ResRef(held) => {
            let mut staged = held.to_string();
            let response = ui.text_edit_singleline(&mut staged);
            if !response.changed() {
                return None;
            }
            // Refused rather than clamped or truncated. A resref has a length
            // and an encoding the format fixes, and silently editing what was
            // typed would hide which of the two was the problem.
            match rakata_core::ResRef::new(&staged) {
                Ok(resref) => Some(GffValue::ResRef(resref)),
                Err(error) => {
                    response.on_hover_text(error.to_string());
                    None
                }
            }
        }
        GffValue::Vector3(held) => vector(ui, held).map(GffValue::Vector3),
        GffValue::Vector4(held) => vector(ui, held).map(GffValue::Vector4),
        // Shown, not edited. The reasons are on this function.
        GffValue::LocalizedString(_)
        | GffValue::Binary(_)
        | GffValue::Struct(_)
        | GffValue::List(_) => {
            ui.weak(render(value));
            None
        }
    }
}

/// The components of a vector, side by side.
///
/// Generic over the length so a three and a four read the same way, which is
/// what they are: the fourth is a `w` and nothing about editing it differs.
fn vector<const N: usize>(ui: &mut Ui, held: &[f32; N]) -> Option<[f32; N]> {
    let mut staged = *held;
    let mut moved = false;
    for component in &mut staged {
        moved |= ui.add(egui::DragValue::new(component).speed(0.1)).changed();
    }
    moved.then_some(staged)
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
    history: &mut History,
    landing: Option<&mut crate::app::search::Landing>,
) -> Option<(GffPath, GffValue)> {
    let choices = openable(session);
    ui.horizontal_wrapped(|ui| {
        ui.label("File");
        let shown = state
            .showing
            .as_ref()
            .and_then(|open| {
                choices
                    .iter()
                    .find(|(_, id)| id == open)
                    .map(|(label, _)| label.clone())
            })
            .unwrap_or_else(|| "none".to_owned());
        egui::ComboBox::from_id_salt("raw-file")
            .selected_text(shown)
            .width(320.0)
            .show_ui(ui, |ui| {
                for (label, id) in &choices {
                    let picked = state.showing.as_ref() == Some(id);
                    if ui.selectable_label(picked, label).clicked() {
                        // The find and what is shut belong to the tree that
                        // was open. Carried across they would hide rows of a
                        // file they were never about.
                        state.showing = Some(id.clone());
                        state.collapsed.clear();
                        state.find.clear();
                    }
                }
            });
        crate::app::widgets::find_bar(ui, &mut state.find);
        if !state.find.trim().is_empty() {
            // Stepping rather than filtering, so the tree keeps its shape and a
            // match is read where it sits rather than in a list of survivors.
            let total = state.found.len();
            if total == 0 {
                ui.weak("no matches");
            } else {
                if ui
                    .small_button("<")
                    .on_hover_text("previous match")
                    .clicked()
                {
                    state.at = (state.at + total - 1) % total;
                    state.stepping = true;
                }
                if ui.small_button(">").on_hover_text("next match").clicked() {
                    state.at = (state.at + 1) % total;
                    state.stepping = true;
                }
                ui.weak(format!("{} of {total}", state.at + 1));
            }
        }
        // The root is the one struct with no row of its own, so its add lives
        // here. Without it a file's top level would be the only struct in the
        // tree nothing could be added to.
        if state.showing.is_some()
            && ui
                .button("add root field")
                .on_hover_text("add a field at the top level of this file")
                .clicked()
        {
            state.adding_field = Some(AddField::new(GffPath::default()));
        }
    });
    ui.separator();

    let Some(id) = state.showing.clone() else {
        ui.label("Pick a file to open its tree.");
        return None;
    };
    let Ok(document) = session.document(&id) else {
        ui.label("That file could not be opened.");
        return None;
    };

    // Rescanned when the text changes. An edit can create or destroy a match,
    // so the document's own edited state is part of what the scan was of:
    // without it, changing a value under a live find leaves the count stale.
    let scanned_for = format!("{}\u{0}{}", state.find, document.revision());
    if state.scanned != scanned_for {
        state.found = matching(document, &state.find);
        state.scanned = scanned_for;
        state.at = 0;
        state.stepping = !state.found.is_empty();
    }

    // Every ancestor of the match reopened, or it sits inside something shut
    // and the tree would scroll to where it is not.
    if state.stepping {
        if let Some(at) = state.found.get(state.at).cloned() {
            state.collapsed.retain(|shut| !at.starts_with(shut));
        }
    }

    // The collapse set is cloned into the key: a handful of paths against the
    // rows not being rebuilt.
    let stale = state.flattened.as_ref().is_none_or(|flattened| {
        flattened.of != id
            || flattened.revision != document.revision()
            || flattened.collapsed != state.collapsed
    });
    if stale {
        state.flattened = Some(Flattened {
            of: id.clone(),
            revision: document.revision(),
            collapsed: state.collapsed.clone(),
            rows: rows(document, &state.collapsed),
        });
    }
    let rows = &state
        .flattened
        .as_ref()
        .expect("the rows were just built if they were not already there")
        .rows;
    if rows.is_empty() {
        ui.label("This file holds nothing.");
        return None;
    }

    let mut toggled: Option<GffPath> = None;
    let mut edit: Option<(GffPath, GffValue)> = None;
    let mut opening: Option<GffPath> = None;
    let mut opening_field: Option<GffPath> = None;
    let mut deleting: Option<GffPath> = None;
    let mut retype: Option<(GffPath, i32)> = None;
    let mut reverting: Option<(GffPath, rakata_formats::Change)> = None;
    let line = ui.text_style_height(&egui::TextStyle::Monospace) + 6.0;
    // The list is virtualised, so a target that is not currently built cannot
    // be asked to scroll itself into view. Its row index times the line height
    // is where it sits, which is the same arithmetic the scroll area itself
    // does.
    // Two things can ask for a scroll: stepping through the find, and a search
    // hit sending somebody here. The find wins where both are live, because
    // `stepping` is only set on the frame the user pressed it and a landing
    // outlives the jump that made it.
    let mut landing = landing;
    let target = state
        .stepping
        .then(|| state.found.get(state.at).cloned())
        .flatten()
        .or_else(|| {
            let landing = landing.as_mut()?;
            let row = rows.iter().find(|row| landing.marks(&id, &row.path))?;
            landing
                .take_scroll(&id, &row.path)
                .then(|| row.path.clone())
        });
    state.stepping = false;
    let jump = target.and_then(|at| {
        let index = rows.iter().position(|row| row.path == at)?;
        // `f32::from` is the only lossless integer conversion and it takes a
        // `u16`, so the index is split rather than cast. Clamping to `u16`
        // instead would send a tree past 65,535 rows to the bottom rather than
        // to the row somebody asked for.
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        let high = u16::try_from(index >> 16).expect("a u32 shifted right 16 fits a u16");
        let low = u16::try_from(index & 0xFFFF).expect("a u32 masked to 16 bits fits a u16");
        Some((f32::from(high) * 65_536.0 + f32::from(low)) * line)
    });
    let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(offset) = jump {
        area = area.vertical_scroll_offset(offset);
    }
    area.show_rows(ui, line, rows.len(), |ui, visible| {
        for row in &rows[visible] {
            // The row somebody was sent to, tinted so a jump into a tree of
            // thousands lands visibly rather than merely nearby.
            let landed = state.found.get(state.at) == Some(&row.path)
                || landing
                    .as_ref()
                    .is_some_and(|landing| landing.marks(&id, &row.path));
            ui.horizontal(|ui| {
                if landed {
                    ui.visuals_mut().override_text_color = Some(LANDED);
                }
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
                let marked = match row.kind {
                    // An element's id records against its list, so nothing
                    // is keyed at the element's own address. Derived from
                    // the list's recorded `before` rather than given a
                    // second record, which is what the review row and the
                    // revert action already do.
                    RowKind::Element => {
                        dirty::under(document, &row.path)
                            || dirty::element_id_moved(document, &row.path)
                    }
                    _ if row.expandable => dirty::under(document, &row.path),
                    _ => dirty::at(document, &row.path).is_some(),
                };
                if marked {
                    crate::app::widgets::dirty_marker(ui);
                }
                ui.monospace(&row.label);
                // Real buttons rather than painted glyphs, so each has a
                // response and an accessibility node behind it.
                match row.kind {
                    RowKind::List => {
                        if ui
                            .small_button("add element")
                            .on_hover_text("append an element to this list")
                            .clicked()
                        {
                            opening = Some(row.path.clone());
                        }
                    }
                    RowKind::Struct | RowKind::Element => {
                        if ui
                            .small_button("add field")
                            .on_hover_text("add a field to this struct")
                            .clicked()
                        {
                            opening_field = Some(row.path.clone());
                        }
                    }
                    RowKind::Scalar => {}
                }
                // Offered on every row, containers included. A container
                // removal is one change entry whose `before` holds the
                // whole subtree, so it reverts exactly and in one row.
                if ui
                    .small_button("delete")
                    .on_hover_text("remove this from the file")
                    .clicked()
                {
                    deleting = Some(row.path.clone());
                }
                // Beside delete, because both act on the row rather than on
                // the value, and ahead of the returns below so every kind of
                // row can carry one. A removed container qualifies: its change
                // is recorded at its own address with the subtree in `before`.
                if let Some(change) = dirty::at(document, &row.path) {
                    let was = change
                        .before
                        .as_ref()
                        .map_or_else(|| "(absent)".to_owned(), crate::app::review::render_value);
                    if crate::app::widgets::revert_button(ui, &was) {
                        reverting = Some((row.path.clone(), change.clone()));
                    }
                }
                // An element's own value is its struct id, which several
                // formats give meaning to and no field repeats. `get_at`
                // cannot serve this row, so the id is what it shows.
                if row.kind == RowKind::Element {
                    if let Ok(held) = document.struct_id_at(&row.path) {
                        ui.label("struct id");
                        let mut staged = held;
                        if ui.add(egui::DragValue::new(&mut staged)).changed() {
                            retype = Some((row.path.clone(), staged));
                        }
                    }
                    return;
                }
                // A container is described rather than edited; its
                // contents are its own rows.
                if row.expandable {
                    if let Ok(value) = document.get_at(&row.path) {
                        ui.weak(render(value));
                    }
                    return;
                }
                let Ok(value) = document.get_at(&row.path) else {
                    return;
                };
                if let Some(staged) = editor(ui, value) {
                    edit = Some((row.path.clone(), staged));
                }
            });
        }
    });

    if let Some(path) = toggled {
        if !state.collapsed.remove(&path) {
            state.collapsed.insert(path);
        }
    }
    if let Some(at) = opening {
        state.adding = Some(AddElement::new(at));
    }
    if let Some(at) = opening_field {
        state.adding_field = Some(AddField::new(at));
    }
    if let Some((at, change)) = reverting {
        if let Err(error) = crate::app::edit::revert_through(history, &id, document, &at, &change) {
            tracing::error!(%at, %error, "a revert did not apply");
        }
    }
    if let Some((at, struct_id)) = retype {
        if let Err(error) = history.around(&id, &at, document, |document| {
            document.set_struct_id_at(&at, struct_id)
        }) {
            tracing::error!(%at, %error, "a struct id change did not apply");
        }
    }
    if let Some(at) = deleting {
        // A scalar goes without asking. It is one value, the review pane shows
        // it left and reverts it, and a prompt for every field would be the
        // kind nobody reads. A container is where the click stops being
        // informed, so that is where the question is.
        // An element has no `get_at`, so its size comes from the list it sits
        // in. It is a container either way and asks before going.
        if let Some(element) = element_value(document, &at) {
            state.deleting = Some(Deletion {
                inside: crate::app::review::values_in(&element) - 1,
                edited_inside: dirty::under(document, &at),
                at,
            });
        } else {
            match document.get_at(&at) {
                Ok(value @ (GffValue::Struct(_) | GffValue::List(_))) => {
                    state.deleting = Some(Deletion {
                        inside: crate::app::review::values_in(value) - 1,
                        edited_inside: dirty::under(document, &at),
                        at,
                    });
                }
                Ok(_) => {
                    if let Err(error) =
                        history.around(&id, &at, document, |document| document.remove_at(&at))
                    {
                        tracing::error!(%at, %error, "a delete did not apply");
                    }
                }
                Err(error) => tracing::error!(%at, %error, "a delete named nothing"),
            }
        }
    }
    // Applied after the rows are drawn, because writing while the tree is
    // being walked would change the thing being read.
    if let Some((at, value)) = edit {
        if let Err(error) =
            history.around(&id, &at, document, |document| document.set_at(&at, value))
        {
            tracing::error!(%at, %error, "a tree edit did not apply");
        }
    }
    if let Some(adding) = state.adding.as_mut() {
        match append_dialog(ui, document, adding) {
            Decision::Pending => {}
            Decision::Cancelled => state.adding = None,
            Decision::Confirmed((at, element)) => {
                match history.around(&id, &at, document, |document| {
                    document.push_element_at(&at, element)
                }) {
                    Ok(index) => {
                        // Opened, so the element the user just made is on screen
                        // rather than hidden inside the node they clicked.
                        state.collapsed.remove(&at);
                        tracing::debug!(%at, index, "an element was appended");
                        state.adding = None;
                    }
                    Err(error) => {
                        // Left open carrying the reason, so the user can correct
                        // what they typed rather than guess why nothing happened.
                        tracing::error!(%at, %error, "an append did not apply");
                        adding.refused = Some(error.to_string());
                    }
                }
            }
        }
    }
    if let Some(deleting) = state.deleting.as_ref() {
        match delete_dialog(ui, deleting) {
            Decision::Pending => {}
            Decision::Cancelled => state.deleting = None,
            Decision::Confirmed(at) => {
                if let Err(error) =
                    history.around(&id, &at, document, |document| document.remove_at(&at))
                {
                    tracing::error!(%at, %error, "a delete did not apply");
                }
                state.deleting = None;
            }
        }
    }
    if let Some(adding) = state.adding_field.as_mut() {
        match field_dialog(ui, document, adding) {
            Decision::Pending => {}
            Decision::Cancelled => state.adding_field = None,
            Decision::Confirmed((at, value)) => {
                match history.around(&id, &at, document, |document| {
                    document.insert_at(&at, value)
                }) {
                    Ok(()) => {
                        if let Some(parent) = at.parent() {
                            state.collapsed.remove(&parent);
                        }
                        tracing::debug!(%at, "a field was added");
                        state.adding_field = None;
                    }
                    Err(error) => {
                        tracing::error!(%at, %error, "an add did not apply");
                        adding.refused = Some(error.to_string());
                    }
                }
            }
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
    /// An append the user has started and not yet confirmed.
    pub(crate) adding: Option<AddElement>,
    /// A field the user has started adding and not yet confirmed.
    pub(crate) adding_field: Option<AddField>,
    /// A container removal waiting on an answer.
    pub(crate) deleting: Option<Deletion>,
    /// Every address matching the find, in tree order.
    ///
    /// Recomputed when the text changes rather than per frame, and when the
    /// document is edited, since an edit can create or destroy a match.
    found: Vec<GffPath>,
    /// Which match the tree is showing, when there are any.
    at: usize,
    /// What `found` was computed from, so a scan runs on a change.
    scanned: String,
    /// The rows last built, and what they were built from.
    flattened: Option<Flattened>,
    /// Whether the current match still needs bringing into view.
    ///
    /// Set when the user steps and cleared on the frame it is honoured. A
    /// scroll repeated every frame would pin the view to the match and make
    /// the tree unscrollable.
    stepping: bool,
}

/// A row list, and the state it describes.
///
/// The key is everything [`rows`] reads. The revision rather than the change
/// map, because a mutation that returns a value to what the file held prunes
/// its row and still moved the tree.
#[derive(Debug, Clone, PartialEq)]
struct Flattened {
    of: DocumentId,
    revision: u64,
    collapsed: BTreeSet<GffPath>,
    rows: Vec<Row>,
}

/// A container the user has asked to remove, and what removing it takes.
///
/// Measured when the question is asked rather than each frame, so the numbers
/// the user is answering about cannot move under the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Deletion {
    /// What goes.
    at: GffPath,
    /// How many values sit inside it.
    inside: usize,
    /// Whether anything under it has already been edited.
    edited_inside: bool,
}

/// A list append in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AddElement {
    /// The list being appended to.
    at: GffPath,
    /// The id as typed, once the user has typed anything.
    ///
    /// `None` means they have not touched it and the schema's own answer
    /// stands. Kept as text rather than a number so the box can be empty, which
    /// is what a format giving the id meaning has to show: a `0` sitting in the
    /// field would read as a default, and for an equipment slot it would be a
    /// real one.
    typed: Option<String>,
    /// Why the last attempt did not land, if one did not.
    ///
    /// Shown in the dialog rather than only logged. An append that fails
    /// silently leaves the user looking at a list that did not grow with
    /// nothing on screen saying why.
    refused: Option<String>,
}

/// What a dialog came back with.
///
/// Three outcomes rather than an option, because "still open" and "closed
/// without doing anything" want opposite responses from the caller and an
/// absent value cannot tell them apart. The first version of the append dialog
/// answered `None` to both, which left the close control clearing the box and
/// leaving the window standing.
#[derive(Debug, Clone, PartialEq)]
enum Decision<T> {
    /// Still open, and the user has not decided.
    Pending,
    /// The user closed it, which writes nothing.
    Cancelled,
    /// The user confirmed this.
    Confirmed(T),
}

/// A field the user is adding, and the struct it goes into.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AddField {
    /// The struct to add to. Empty names the file's root.
    at: GffPath,
    /// The label as typed, which is not yet known to be one a GFF can hold.
    label: String,
    /// The type the user picked, used only where the schema leaves it open.
    kind: GffType,
    /// The value as it stands.
    value: GffValue,
    /// The value the schema last offered for this label and type.
    ///
    /// Kept so an edit survives the next frame. Without it the dialog would
    /// rewrite `value` from the schema on every redraw and the box could not be
    /// typed in at all.
    started_at: Option<GffValue>,
    /// Why the last attempt did not land, if one did not.
    refused: Option<String>,
}

impl AddField {
    /// A field being added to `at`, before a label has been typed.
    ///
    /// The value is left for the first frame to fill in, since what it should
    /// be depends on a label nobody has entered yet.
    fn new(at: GffPath) -> Self {
        Self {
            at,
            label: String::new(),
            kind: GffType::UInt8,
            value: GffValue::UInt8(0),
            started_at: None,
            refused: None,
        }
    }

    /// The label, if what has been typed is one this dialog will add under.
    ///
    /// A label has a length and an encoding the format fixes, so this refuses
    /// rather than truncating: silently shortening what somebody typed would
    /// add a field under a name they did not choose.
    ///
    /// The empty label is the one refusal that is this dialog's own rather than
    /// the format's. A GFF can carry one, but a blank box is an unfinished form
    /// rather than a decision, and a field added under no name is one the user
    /// cannot then find in the tree to undo.
    fn label(&self) -> Option<GffLabel> {
        let typed = self.label.trim();
        if typed.is_empty() {
            return None;
        }
        GffLabel::new(typed).ok()
    }
}

impl AddElement {
    /// An append just started, with the schema's answer still standing.
    fn new(at: GffPath) -> Self {
        Self {
            at,
            typed: None,
            refused: None,
        }
    }

    /// The id this append would write, if what is in the box is a number.
    fn id(&self, choice: ElementIdChoice) -> Option<i32> {
        match &self.typed {
            Some(text) => text.trim().parse().ok(),
            None => choice.shown(),
        }
    }

    /// What the box shows.
    fn text(&self, choice: ElementIdChoice) -> String {
        match &self.typed {
            Some(text) => text.clone(),
            None => choice.shown().map_or_else(String::new, |id| id.to_string()),
        }
    }
}

/// Draws the append dialog, answering the element to add once confirmed.
///
/// Modal, so nothing can edit the tree underneath it and the schema's answer
/// cannot go stale between opening and confirming. It is recomputed each frame
/// regardless, since that costs a schema walk and removes the question.
fn append_dialog(
    ui: &mut Ui,
    document: &GffDocument,
    adding: &mut AddElement,
) -> Decision<(GffPath, GffStruct)> {
    let choice = schema::new_element_id(document, &adding.at);
    let mut outcome = Decision::Pending;
    let mut open = true;

    egui::Window::new("Add list element")
        .id(egui::Id::new("raw-add-element"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ui.ctx(), |ui| {
            ui.label(format!("Appending to {}", adding.at));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Struct id");
                if choice.editable() {
                    let mut text = adding.text(choice);
                    if ui.text_edit_singleline(&mut text).changed() {
                        adding.typed = Some(text);
                    }
                } else {
                    // A label rather than a disabled box. The format decides
                    // this one and a greyed-out control still invites a click.
                    ui.monospace(choice.shown().unwrap_or_default().to_string());
                }
            });
            ui.weak(explain(choice));
            if let Some(refused) = &adding.refused {
                ui.colored_label(egui::Color32::from_rgb(0xD0, 0x50, 0x50), refused);
            }

            let id = adding.id(choice);
            ui.separator();
            ui.horizontal(|ui| {
                // Refused rather than defaulted. An append with a silently
                // substituted id is the failure the whole policy is about.
                let ready = id.is_some();
                if ui.add_enabled(ready, egui::Button::new("Add")).clicked() {
                    if let Some(id) = id {
                        outcome = Decision::Confirmed((adding.at.clone(), GffStruct::new(id)));
                    }
                }
                if ui.button("Cancel").clicked() {
                    outcome = Decision::Cancelled;
                }
                if !ready {
                    ui.weak("enter a whole number");
                }
            });
        });

    // The window's own close control and the Cancel button are one action, so
    // they answer the same way.
    if open {
        outcome
    } else {
        Decision::Cancelled
    }
}

/// Draws the add-field dialog, answering the field to insert once confirmed.
///
/// # One dialog, because they are one decision
///
/// A value cannot be chosen before its type, and the document refuses a write
/// that would change a field's type afterwards, so retyping means removing the
/// field and adding it again. Splitting these across steps would offer a choice
/// the next step invalidates.
///
/// Where the schema declares the label, the type is not a choice at all: that
/// label holds what the format says it holds, and offering the rest would be
/// offering wrong ones.
fn field_dialog(
    ui: &mut Ui,
    document: &GffDocument,
    adding: &mut AddField,
) -> Decision<(GffPath, GffValue)> {
    let label = adding.label();
    let declared = label.and_then(|label| schema::declared_type(document, &adding.at, label));
    let kind = declared.unwrap_or(adding.kind);

    // The value follows the type and the label together, since either can
    // change what the field should start at. Compared against what was last
    // offered rather than against the value itself, so an edit the user has
    // made is not thrown away on the next frame.
    let start = schema::starting_value(document, &adding.at, label, kind);
    if adding.started_at.as_ref() != Some(start.value()) {
        adding.started_at = Some(start.value().clone());
        adding.value = start.value().clone();
    }

    let mut outcome = Decision::Pending;
    let mut open = true;

    egui::Window::new("Add field")
        .id(egui::Id::new("raw-add-field"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ui.ctx(), |ui| {
            let into = if adding.at.segments().is_empty() {
                "the file's root".to_owned()
            } else {
                adding.at.to_string()
            };
            ui.label(format!("Adding to {into}"));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Label");
                ui.text_edit_singleline(&mut adding.label);
            });

            ui.horizontal(|ui| {
                ui.label("Type");
                match declared {
                    Some(declared) => {
                        ui.monospace(declared.name());
                        ui.weak("fixed by the format for this label");
                    }
                    None => {
                        egui::ComboBox::from_id_salt("raw-add-field-type")
                            .selected_text(kind.name())
                            .show_ui(ui, |ui| {
                                // From the format's own list, so a wire type
                                // added later shows up without being added here.
                                for offered in GffType::ALL {
                                    ui.selectable_value(&mut adding.kind, *offered, offered.name());
                                }
                            });
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Value");
                if let Some(staged) = editor(ui, &adding.value) {
                    adding.value = staged;
                }
            });
            // Where the starting value came from, said out loud. An unmodelled
            // zero is flagged rather than presented as an answer, because for a
            // field naming a thing rather than counting one it is not neutral.
            match &start {
                schema::StartingValue::Unmodelled(_) => {
                    ui.colored_label(crate::app::widgets::NOTE, start.explain());
                }
                schema::StartingValue::Engine(_) | schema::StartingValue::Ours(_) => {
                    ui.weak(start.explain());
                }
            }
            if let Some(refused) = &adding.refused {
                ui.colored_label(egui::Color32::from_rgb(0xD0, 0x50, 0x50), refused);
            }

            ui.separator();
            ui.horizontal(|ui| {
                let label = adding.label();
                if ui
                    .add_enabled(label.is_some(), egui::Button::new("Add"))
                    .clicked()
                {
                    if let Some(label) = label {
                        let at = adding.at.then(GffPathSegment::Field(label));
                        outcome = Decision::Confirmed((at, adding.value.clone()));
                    }
                }
                if ui.button("Cancel").clicked() {
                    outcome = Decision::Cancelled;
                }
                if label.is_none() {
                    ui.weak("a label is up to 16 bytes of Windows-1252");
                }
            });
        });

    if open {
        outcome
    } else {
        Decision::Cancelled
    }
}

/// Asks before removing a container, saying what goes with it.
///
/// A container removal is one entry in the change map whose `before` carries
/// the whole subtree, so it reverts exactly and in one row. That is what makes
/// it safe to offer; it is also what makes it easy to click without realising
/// the size of it, since the tree reaches module states of tens of thousands of
/// values.
fn delete_dialog(ui: &mut Ui, deleting: &Deletion) -> Decision<GffPath> {
    let mut outcome = Decision::Pending;
    let mut open = true;

    egui::Window::new("Delete")
        .id(egui::Id::new("raw-delete"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ui.ctx(), |ui| {
            ui.monospace(deleting.at.to_string());
            ui.label(match deleting.inside {
                1 => "One value goes with it.".to_owned(),
                inside => format!("{inside} values go with it."),
            });

            if deleting.edited_inside {
                // Said only when it is true, and it is the one thing about
                // this that is not obvious: reverting the removal later brings
                // back the file's version of the subtree, so an edit made
                // inside it before now does not survive the round trip.
                ui.separator();
                ui.colored_label(
                    crate::app::widgets::NOTE,
                    "Something inside this has been edited. Undoing the removal restores what \
                     the file held, so those edits will not come back with it.",
                );
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Delete").clicked() {
                    outcome = Decision::Confirmed(deleting.at.clone());
                }
                if ui.button("Cancel").clicked() {
                    outcome = Decision::Cancelled;
                }
            });
        });

    if open {
        outcome
    } else {
        Decision::Cancelled
    }
}

/// What to tell the user about how much say they have over the id.
fn explain(choice: ElementIdChoice) -> &'static str {
    match choice {
        ElementIdChoice::Settled(_) => {
            "This format fixes the id. An element carrying a different one is skipped."
        }
        ElementIdChoice::Suggested(_) => {
            "What files of this kind carry here. Nothing in the engine tests it."
        }
        ElementIdChoice::Ask => {
            "This format gives the id meaning, so there is no default to offer."
        }
    }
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

    /// A row whose value has moved can be put back, leaving nothing staged.
    ///
    /// The tree draws its own row instead of going through `Editor::field`, so
    /// it reaches the revert itself. Covers the operation and not the button
    /// that calls it, so a row that stopped offering one passes this.
    #[test]
    fn a_changed_row_can_be_put_back() {
        let mut document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let mut history = History::default();
        let id = DocumentId::party_table();
        let at = path("PT_GOLD");

        let before = document
            .get_at(&at)
            .expect("the fixture carries gold")
            .clone();
        document
            .set_at(&at, GffValue::UInt32(4321))
            .expect("it writes");

        let change = crate::app::dirty::at(&document, &at)
            .expect("an edited address records a change")
            .clone();
        crate::app::edit::revert_through(&mut history, &id, &mut document, &at, &change)
            .expect("the revert applies");

        assert_eq!(
            document.get_at(&at),
            Ok(&before),
            "the value did not go back"
        );
        assert!(
            document.changes().is_empty(),
            "the file matches what was opened and still reads as edited"
        );
    }

    /// A revert is a step the undo stack can take back.
    ///
    /// It goes through the same recorder every other action does. An undo
    /// stack missing this step is worse than none: the key stops meaning "the
    /// last thing I did".
    #[test]
    fn a_revert_is_itself_undoable() {
        let mut session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");
        let mut history = History::default();
        let id = DocumentId::party_table();
        let at = path("PT_GOLD");

        {
            let document = session.document(&id).expect("the party table opens");
            document
                .set_at(&at, GffValue::UInt32(4321))
                .expect("it writes");
            let change = crate::app::dirty::at(document, &at)
                .expect("a change")
                .clone();
            crate::app::edit::revert_through(&mut history, &id, document, &at, &change)
                .expect("the revert applies");
        }

        // A gesture stays open while the frame is still writing, so it settles
        // on the first frame that does not. Two frames is what a real edit
        // takes: the one it happened in, and the next.
        history.end_frame(&mut session, false);
        history.end_frame(&mut session, false);
        assert!(
            history.next_undo().is_some(),
            "the revert never became an undoable step"
        );

        history.undo(&mut session);
        assert_eq!(
            session.document(&id).expect("still open").get_at(&at),
            Ok(&GffValue::UInt32(4321)),
            "undoing the revert did not bring the edit back"
        );
    }

    /// Nothing collapsed shows every value the file holds, plus a row for each
    /// list element, and nothing else.
    ///
    /// The tree is deliberately not the walk. A list element is a `GffStruct`
    /// and the walk yields `&GffValue`, so it descends through an element
    /// without ever yielding it; the row is synthesised here because a user
    /// needs somewhere to see an element's struct id and to delete one item.
    #[test]
    fn an_open_tree_is_the_file_plus_a_row_per_element() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let shown = rows(&document, &BTreeSet::new());

        let walked: BTreeSet<GffPath> = document.gff().root.walk().map(|(path, _)| path).collect();
        assert!(
            walked.len() > 50,
            "the fixture is too small to have tested this"
        );

        let (elements, values): (Vec<&Row>, Vec<&Row>) =
            shown.iter().partition(|row| row.kind == RowKind::Element);
        assert!(!elements.is_empty(), "the fixture holds no list elements");

        // Every walked value has a row and nothing beyond them does.
        let shown_values: BTreeSet<GffPath> = values.iter().map(|row| row.path.clone()).collect();
        assert_eq!(shown_values, walked, "the value rows are not the walk");

        // Every element row is an index address, and each is distinct.
        let mut seen = BTreeSet::new();
        for row in &elements {
            assert!(
                matches!(row.path.segments().last(), Some(GffPathSegment::Index(_))),
                "`{}` is an element row without an index address",
                row.path
            );
            assert!(seen.insert(row.path.clone()), "`{}` listed twice", row.path);
        }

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
        let open = rows(&document, &BTreeSet::new());

        let container = open
            .iter()
            .find(|row| row.expandable)
            .expect("the fixture nests")
            .path
            .clone();
        let under = open
            .iter()
            .filter(|row| row.path != container && row.path.starts_with(&container))
            .count();
        assert!(under > 0, "the container chosen holds nothing");

        let mut shut = BTreeSet::new();
        shut.insert(container.clone());
        let closed = rows(&document, &shut);

        assert_eq!(closed.len(), open.len() - under, "the wrong rows went");
        assert!(
            closed.iter().any(|row| row.path == container),
            "the collapsed node hid itself"
        );
        assert!(
            !closed
                .iter()
                .any(|row| row.path != container && row.path.starts_with(&container)),
            "a descendant of a shut node is still drawn"
        );
    }

    /// The row cache key moves with everything `rows` reads.
    ///
    /// A wrong cache is worse than a slow one: the tree would draw rows for a
    /// document that no longer exists, every address on them would still
    /// resolve, and an edit would land somewhere the user was not looking.
    #[test]
    fn the_row_cache_key_moves_with_everything_rows_reads() {
        let mut document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let at = path("JNL_Entries[0].JNL_State");

        let before = (document.revision(), rows(&document, &BTreeSet::new()).len());
        let held = document.remove_at(&at).expect("the stage is there");
        let after = (document.revision(), rows(&document, &BTreeSet::new()).len());
        assert_ne!(before.0, after.0, "a removal did not move the revision");
        assert_ne!(before.1, after.1, "a removal did not change the rows");

        // Putting it back is another mutation even though the change map
        // prunes to empty, so a key on the change map would read as unedited
        // here while the tree had moved twice.
        document.insert_at(&at, held).expect("it goes back");
        assert!(
            document.changes().is_empty(),
            "the round trip left a change, so the pruned case is untested"
        );
        assert!(
            document.revision() > after.0,
            "the restoring mutation did not count"
        );

        // Collapsing changes the rows without touching the document, which is
        // why the key carries the collapse set as well.
        let container = rows(&document, &BTreeSet::new())
            .into_iter()
            .find(|row| row.expandable)
            .expect("the fixture nests");
        let mut shut = BTreeSet::new();
        shut.insert(container.path);
        assert_ne!(
            rows(&document, &shut).len(),
            rows(&document, &BTreeSet::new()).len(),
            "collapsing changed nothing, so the key's third part is untested"
        );
    }

    /// A find names the nodes that match and nothing else.
    ///
    /// A container counting as a match on a descendant's behalf would be a
    /// stop nobody asked for: walking a hundred structs to reach one field.
    #[test]
    fn a_find_names_only_what_matches() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let all = rows(&document, &BTreeSet::new());
        let deep = all
            .iter()
            .find(|row| row.depth > 0 && !row.expandable)
            .expect("the fixture nests")
            .clone();

        let hits = matching(&document, &deep.label);
        assert!(
            hits.contains(&deep.path),
            "the row searched for is not among its own matches"
        );
        for hit in &hits {
            assert!(
                label_of(hit)
                    .to_ascii_lowercase()
                    .contains(&deep.label.to_ascii_lowercase())
                    || document.get_at(hit).is_ok_and(|value| render(value)
                        .to_ascii_lowercase()
                        .contains(&deep.label.to_ascii_lowercase())),
                "`{hit}` matches neither by label nor by value"
            );
        }
    }

    /// The tree keeps its shape while a find is live.
    ///
    /// The whole difference between finding and filtering. A filtered tree
    /// answers what matched and loses where it sits, and where it sits is most
    /// of what a tree is for.
    #[test]
    fn a_find_does_not_narrow_the_tree() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let before = rows(&document, &BTreeSet::new()).len();
        let deep = rows(&document, &BTreeSet::new())
            .into_iter()
            .find(|row| row.depth > 0 && !row.expandable)
            .expect("the fixture nests");

        assert!(
            !matching(&document, &deep.label).is_empty(),
            "the needle matches nothing, so this proves nothing"
        );
        assert_eq!(
            rows(&document, &BTreeSet::new()).len(),
            before,
            "the tree lost rows to a find"
        );
    }

    /// Matches come back in tree order, so stepping goes down the file.
    #[test]
    fn matches_arrive_in_tree_order() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let order: Vec<GffPath> = rows(&document, &BTreeSet::new())
            .into_iter()
            .map(|row| row.path)
            .collect();

        let hits = matching(&document, "JNL");
        assert!(hits.len() > 2, "too few matches to have an order");
        let mut last = None;
        for hit in &hits {
            let Some(seen) = order.iter().position(|row| row == hit) else {
                continue;
            };
            if let Some(last) = last {
                assert!(seen > last, "`{hit}` came back out of tree order");
            }
            last = Some(seen);
        }
    }

    /// A find matches a value, not only a label.
    ///
    /// Somebody looking for a quest they know is at stage 30 types 30.
    #[test]
    fn a_find_matches_a_value() {
        let document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let at = path("JNL_Entries[0].JNL_State");
        let stage = render(document.get_at(&at).expect("a stage"));

        assert!(
            matching(&document, &stage).contains(&at),
            "searching for a stage's own value did not find it"
        );
    }

    /// A container carries the mark of a change under it, so an edit inside a
    /// shut node is still visible.
    #[test]
    fn a_shut_container_still_shows_that_something_under_it_changed() {
        let mut document = document_of("000000 - QUICKSAVE", "PARTYTABLE.res");
        let at = path("JNL_Entries[0].JNL_State");
        let before = document.get_at(&at).expect("a stage").clone();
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

    /// An edit made at a tree address lands and reaches the review pane.
    ///
    /// What is not asserted here is that every value type has a control.
    /// `editor` matches on `GffValue` with no wildcard arm, so a variant added
    /// to the format fails to compile rather than falling silently into the
    /// read-only case. A list of variants written out here would be a copy of
    /// that match which could drift from it.
    #[test]
    fn the_tree_edits_what_it_says_it_edits() {
        let mut document = document_of("000000 - QUICKSAVE", "savenfo.res");
        let at = path("TIMEPLAYED");
        let before = document.get_at(&at).expect("a playtime").clone();
        let GffValue::UInt32(seconds) = before else {
            unreachable!("playtime is a u32")
        };

        document
            .set_at(&at, GffValue::UInt32(seconds + 60))
            .expect("the address resolves");
        assert_eq!(
            document.get_at(&at).expect("still there"),
            &GffValue::UInt32(seconds + 60)
        );
        assert!(
            dirty::at(&document, &at).is_some(),
            "an edit made through the tree left no change for the review pane"
        );

        // And the type is held: the document refuses a write that would change
        // it, which is what every widget above is built around.
        let refused = document.set_at(&at, GffValue::Int32(0));
        assert!(
            refused.is_err(),
            "a field accepted a value of a different type"
        );
    }

    /// An empty list is still a list, which is the case `expandable` misses.
    ///
    /// A list with nothing in it has nothing to expand into, so gating the add
    /// affordance on `expandable` would refuse to add to exactly the list a
    /// user most wants to put something in.
    #[test]
    fn an_empty_list_still_offers_somewhere_to_add() {
        let document = one_of_each();
        let shown = rows(&document, &BTreeSet::new());

        let empty = shown
            .iter()
            .find(|row| row.label == "Empty")
            .expect("the fixture carries an empty list");
        assert_eq!(
            empty.kind,
            RowKind::List,
            "an empty list was not offered as a list"
        );
        assert!(!empty.expandable, "an empty list claimed something inside");

        let filled = shown
            .iter()
            .find(|row| row.label == "Filled")
            .expect("the fixture carries a filled list");
        assert_eq!(filled.kind, RowKind::List);
        assert!(filled.expandable);

        // An empty struct is the same case one kind over: nothing inside, and
        // still the thing a user wants to add a field to.
        let hollow = shown
            .iter()
            .find(|row| row.label == "Hollow")
            .expect("the fixture carries an empty struct");
        assert_eq!(hollow.kind, RowKind::Struct);
        assert!(!hollow.expandable);

        // And a scalar takes neither, so the buttons do not follow the label
        // around the tree.
        let scalar = shown
            .iter()
            .find(|row| row.label == "Mark")
            .expect("the fixture carries a scalar");
        assert_eq!(scalar.kind, RowKind::Scalar);
        assert!(!scalar.expandable);
    }

    /// Nothing typed follows the schema, and a settled id reads back as itself.
    #[test]
    fn an_untouched_box_shows_what_the_schema_answered() {
        let adding = AddElement::new(path("Filled"));
        assert_eq!(adding.text(ElementIdChoice::Settled(3)), "3");
        assert_eq!(adding.id(ElementIdChoice::Settled(3)), Some(3));
        assert_eq!(adding.text(ElementIdChoice::Suggested(14)), "14");
    }

    /// A choice with nothing behind it shows an empty box and adds nothing
    /// until the user fills it.
    ///
    /// The rendering half of the equipment-slot rule. A `0` sitting in the box
    /// would be a real slot presented as a default.
    #[test]
    fn an_ask_shows_nothing_and_refuses_until_it_is_answered() {
        let untouched = AddElement::new(path("Filled"));
        assert_eq!(untouched.text(ElementIdChoice::Ask), "");
        assert_eq!(
            untouched.id(ElementIdChoice::Ask),
            None,
            "an unanswered id was ready to write"
        );

        let typed = |text: &str| AddElement {
            typed: Some(text.to_owned()),
            ..AddElement::new(path("Filled"))
        };
        assert_eq!(typed("  17 ").id(ElementIdChoice::Ask), Some(17));
        assert_eq!(
            typed("shoulder").id(ElementIdChoice::Ask),
            None,
            "text that is not a number was accepted as an id"
        );
    }

    /// A label is refused rather than trimmed to fit.
    ///
    /// A GFF label has a length and an encoding the format fixes. Shortening
    /// what somebody typed would add the field under a name they did not
    /// choose, and they would have no way to tell from the tree afterwards.
    ///
    /// The empty case is this dialog's own refusal rather than the format's:
    /// `GffLabel::new("")` succeeds, so nothing below would have stopped an
    /// unfilled box from adding a field nobody could find again.
    #[test]
    fn a_label_a_gff_cannot_hold_is_refused_rather_than_cut_down() {
        let with = |text: &str| AddField {
            label: text.to_owned(),
            ..AddField::new(GffPath::default())
        };

        assert!(
            GffLabel::new("").is_ok(),
            "the format started refusing an empty label, so this refusal moved"
        );
        assert!(
            with("   ").label().is_none(),
            "an unfilled box was ready to add a field"
        );
        assert!(
            with("ThisLabelIsFarTooLongForAGff").label().is_none(),
            "an over-long label was accepted, so it would have been cut down"
        );

        // Surrounding space is the user's typing rather than part of the name.
        assert_eq!(
            with("  Mark  ").label().map(|label| label.to_string()),
            Some("Mark".to_owned())
        );
    }

    /// The value follows the type, so a field is never inserted holding what a
    /// previously chosen type left behind.
    #[test]
    fn changing_the_type_reseeds_the_value() {
        let document = one_of_each();
        let root = GffPath::default();
        let unnamed = GffLabel::new("RakataOwnField").expect("the test's own label fits");

        for kind in [GffType::UInt8, GffType::ResRef, GffType::Single] {
            let start = schema::starting_value(&document, &root, Some(unnamed), kind);
            assert_eq!(
                rakata_formats::schema::gff_value_type(start.value()),
                kind,
                "a starting value did not match the type it was asked for"
            );
        }
    }

    /// An element row shows and edits the struct id, which is the one thing
    /// about an element `get_at` cannot reach.
    #[test]
    fn an_element_row_carries_the_struct_id() {
        let mut document = one_of_each();
        let element = path("Filled[0]");

        assert!(
            document.get_at(&element).is_err(),
            "an element became an addressable value, so this row has another job"
        );
        assert_eq!(document.struct_id_at(&element), Ok(0));

        document
            .set_struct_id_at(&element, 7)
            .expect("the element is there");
        assert_eq!(document.struct_id_at(&element), Ok(7));

        // Recorded against the list, which is why the element's own marker has
        // to be derived rather than looked up.
        let keys: Vec<String> = document.changes().keys().map(ToString::to_string).collect();
        assert_eq!(keys, vec!["Filled".to_owned()]);
        assert!(dirty::at(&document, &element).is_none());
        assert!(dirty::element_id_moved(&document, &element));
    }

    /// The derived marker answers nothing rather than guessing once the list
    /// has changed length, because a removal shifts every sibling after it and
    /// `before[i]` stops naming the element now at `i`.
    #[test]
    fn a_shifted_list_does_not_report_an_id_that_did_not_move() {
        // Two elements with different ids, as the file holds them. Removing
        // the first shifts the second into index zero, so a naive comparison
        // of `before[0]` against what sits at zero now reports a move nobody
        // made. An append cannot show this: it leaves every existing element
        // where it was, so `before` just runs short.
        let mut document = one_of_each();
        document
            .push_element_at(&path("Filled"), GffStruct::new(7))
            .expect("the list is there");
        let bytes = document.save().expect("two elements encode");
        let mut document = GffDocument::open(&bytes).expect("what the writer wrote, it reads");

        let first = path("Filled[0]");
        assert_eq!(document.struct_id_at(&first), Ok(0));
        assert_eq!(document.struct_id_at(&path("Filled[1]")), Ok(7));

        document.remove_at(&first).expect("the element is there");
        assert_eq!(
            document.struct_id_at(&first),
            Ok(7),
            "the fixture did not shift, so this asserts nothing"
        );
        assert!(
            !dirty::element_id_moved(&document, &first),
            "a shifted sibling was reported as an id somebody changed"
        );

        // The list itself is marked, so nothing is hidden by the refusal.
        assert!(dirty::under(&document, &path("Filled")));
    }

    /// A container removal is one row that carries the whole subtree, and
    /// reverting it restores the file's version.
    ///
    /// The claim the delete dialog makes, pinned here. The second half is the
    /// part worth warning about: an edit made inside the container before it
    /// was removed does not come back, because `before` is what the file held
    /// rather than what the tree held a moment ago.
    #[test]
    fn removing_a_container_reverts_to_the_file_and_not_to_the_interim() {
        let mut document = one_of_each();
        let inner = path("Filled[0].Mark");
        let list = path("Filled");

        document
            .set_at(&inner, GffValue::UInt8(42))
            .expect("the element carries a mark");
        let removed = document.remove_at(&list).expect("the list is there");
        assert!(matches!(removed, GffValue::List(_)));

        // One row, addressed at the container, carrying everything that went.
        let keys: Vec<String> = document.changes().keys().map(ToString::to_string).collect();
        assert_eq!(keys, vec!["Filled".to_owned()]);

        let change = document.changes().get(&list).expect("the row is there");
        assert_eq!(change.current, None);
        let Some(GffValue::List(before)) = &change.before else {
            unreachable!("a removed list records the list it was")
        };
        assert_eq!(
            before[0].fields[0].value,
            GffValue::UInt8(0),
            "the recorded subtree carried the interim edit rather than the file's value"
        );
    }

    /// What the delete dialog counts is the subtree, not the immediate
    /// children, so the number a user answers about is the real one.
    #[test]
    fn a_container_counts_everything_beneath_it() {
        let document = one_of_each();
        let list = document.get_at(&path("Filled")).expect("the list is there");

        // The list, its one element, and that element's one field.
        assert_eq!(crate::app::review::values_in(list), 3);

        let scalar = document.get_at(&path("Mark")).expect("the scalar is there");
        assert_eq!(crate::app::review::values_in(scalar), 1);
    }

    /// An append through the policy lands with the id the policy chose.
    ///
    /// The end of the chain: `ItemList` is declared positional, so the element
    /// added has to carry its own index rather than whatever the one above it
    /// carried.
    #[test]
    fn an_appended_element_carries_the_id_the_policy_chose() {
        const UTC: &[u8] = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/test.utc"
        ));
        let mut document = GffDocument::open(UTC).expect("the fixture is a UTC");
        let at = path("ItemList");

        let choice = crate::app::schema::new_element_id(&document, &at);
        let id = choice
            .shown()
            .expect("a positional list settles on an index");
        let index = document
            .push_element(&at.to_string(), rakata_formats::GffStruct::new(id))
            .expect("the list is there");

        assert_eq!(
            i32::try_from(index).expect("the fixture's inventory is small"),
            id,
            "a positional element did not carry its own index"
        );
        assert!(document.is_edited(), "the append left no change to review");
    }

    /// A document carrying one of each container, empty and filled, plus a
    /// scalar, so a row's kind can be told apart from what is inside it.
    fn one_of_each() -> GffDocument {
        use rakata_formats::{Gff, GffField};

        let field = |name: &str, value: GffValue| GffField {
            label: GffLabel::new(name).expect("the test's own label fits"),
            value,
        };
        let root = GffStruct {
            struct_id: -1,
            fields: vec![
                field("Mark", GffValue::UInt32(5)),
                field("Empty", GffValue::List(Vec::new())),
                field(
                    "Filled",
                    GffValue::List(vec![GffStruct {
                        struct_id: 0,
                        fields: vec![field("Mark", GffValue::UInt8(0))],
                    }]),
                ),
                field("Hollow", GffValue::Struct(Box::new(GffStruct::new(0)))),
            ],
        };
        let bytes = rakata_formats::write_gff_to_vec(&Gff::generic(root))
            .expect("two containers and a scalar encode");
        GffDocument::open(&bytes).expect("what the writer produced, the reader reads")
    }

    /// The picker reaches all three tiers of a save, not just the sidecars.
    ///
    /// The tree was pinned to `savenfo.res` with no way to change it, which
    /// left the largest thing in a save unreachable: a visited module's `GIT`
    /// is the dynamic state and no typed panel models it in full.
    #[test]
    fn every_tier_of_the_save_can_be_opened() {
        let session = SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts");

        let choices = openable(&session);
        let kinds =
            |want: fn(&DocumentId) -> bool| choices.iter().filter(|(_, id)| want(id)).count();

        assert!(
            kinds(|id| matches!(id, DocumentId::Sidecar(_))) > 1,
            "only one sidecar was offered, which is what the pinned tree already had"
        );
        assert!(
            kinds(|id| matches!(id, DocumentId::Session(_))) > 0,
            "no session resource was offered"
        );
        assert!(
            kinds(|id| matches!(id, DocumentId::Module { .. })) > 0,
            "no module state was offered"
        );

        // Neither the archive nor the screenshot is a tree, and offering one
        // would open on an error.
        assert!(
            !choices.iter().any(|(label, _)| {
                label.contains("SAVEGAME.sav") || label.contains("Screen.tga")
            }),
            "a file that is not a GFF was offered as a tree"
        );

        // And every choice opens. A picker listing something that cannot be
        // read would be a menu of errors.
        let mut session = session;
        for (label, id) in &choices {
            assert!(
                session.document(id).is_ok(),
                "`{label}` was offered and will not open"
            );
        }
    }
}
