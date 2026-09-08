//! Every place the player has been, and what is standing in it.
//!
//! # This replaces a panel that showed doors
//!
//! A module's dynamic state carries twelve kinds of object. The projection this
//! port replaces mapped one of them, so eleven were unreachable from a tool
//! whose whole job is reaching them.
//!
//! # Every visited module, not the one you are standing in
//!
//! A save keeps a copy of the state of every module the player entered, not
//! only the current one. Somebody fixing a door they locked themselves out of
//! two areas ago needs the module they were in then, and a panel showing only
//! the active one cannot get them there.
//!
//! # A module's state is a resource inside a nested archive
//!
//! The save's archive holds one archive per visited module, and the state is
//! inside that. Addressing it goes by resource type rather than by name,
//! because the `ARE` and `GIT` in there carry the *area's* name, which the
//! module's name does not give you.
//!
//! Opening one keeps it, because the session holds documents until a commit.
//! That matters here more than anywhere else: a late-game module's state runs
//! to megabytes and the accessor behind it re-parses on every call.

use egui::Ui;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::{GffDocument, GffValue};

use crate::app::dirty;
use crate::session::{DocumentId, SaveSession};

/// The object lists a module's dynamic state carries, in the order a person
/// would look for them.
///
/// Named rather than discovered, so a list the engine stopped writing shows as
/// absent instead of vanishing from the panel silently.
const LISTS: [(&str, &str); 11] = [
    ("Creatures", "Creature List"),
    ("Doors", "Door List"),
    ("Placeables", "Placeable List"),
    ("Stores", "StoreList"),
    ("Triggers", "TriggerList"),
    ("Waypoints", "WaypointList"),
    ("Sounds", "SoundList"),
    ("Encounters", "Encounter List"),
    ("Cameras", "CameraList"),
    ("Area effects", "AreaEffectList"),
    // The engine's own name for the item list is a bare `List`.
    ("Items", "List"),
];

// Party members left behind at a transition are not here. They are written
// into the module's `IFO` under a bare `Creature List`, which is the same
// label the dynamic state uses for area creatures, so listing them from here
// would show one list twice under two names.

/// One module's saved dynamic state.
fn git_of(module: ResRef) -> DocumentId {
    DocumentId::Module {
        module,
        resource: ResourceType::Git.into(),
    }
}

/// What one object row reads as.
///
/// A tag is what a person recognises and most objects carry one. Falling back
/// to the object's own name and then to the index means a row always says
/// something, rather than a column of blanks where the untagged objects are.
///
/// No `TemplateResRef`. A saved module serialises each object's whole state
/// rather than a reference to the blueprint it came from, so the label is not
/// there to read: across the fixture corpus, none of the placements in any
/// visited module carries one. `git.md` and `save_deep_dive.md` both say so,
/// the latter as a callout warning against reaching for the blueprint when
/// reading a savegame.
fn describe(element: &rakata_formats::GffStruct, at: usize) -> String {
    for label in ["Tag", "LocalizedName"] {
        match element.field(label) {
            Some(GffValue::String(text)) if !text.is_empty() => return text.clone(),
            _ => {}
        }
    }
    format!("[{at}]")
}

/// Where an object is, when it says.
fn position(element: &rakata_formats::GffStruct) -> Option<String> {
    let axis = |label: &str| match element.field(label) {
        Some(GffValue::Single(value)) => Some(*value),
        _ => None,
    };
    Some(format!(
        "{:.1}, {:.1}, {:.1}",
        axis("XPosition")?,
        axis("YPosition")?,
        axis("ZPosition")?
    ))
}

/// Draws the panel.
pub(super) fn render(ui: &mut Ui, session: &mut SaveSession, state: &mut WorldState) {
    let visited: Vec<ResRef> = session.save().modules().copied().collect();
    if visited.is_empty() {
        ui.label("This save records no visited modules.");
        return;
    }
    let active = session
        .save()
        .nfo()
        .and_then(|nfo| ResRef::new(&nfo.last_module).ok());
    if state.showing.is_none_or(|shown| !visited.contains(&shown)) {
        state.showing = active.or_else(|| visited.first().copied());
    }
    let Some(showing) = state.showing else { return };

    ui.horizontal_wrapped(|ui| {
        for module in &visited {
            // The active one is marked rather than sorted first: a player
            // looks for the area they remember, and moving it would move it
            // out from under them between saves.
            let label = if Some(*module) == active {
                format!("{module} (here)")
            } else {
                module.to_string()
            };
            ui.selectable_value(&mut state.showing, Some(*module), label);
        }
    });
    ui.separator();

    let Ok(document) = session.document(&git_of(showing)) else {
        ui.label("That module's saved state could not be opened.");
        return;
    };
    lists(ui, document, state);
}

/// The object lists, and whichever one is open.
fn lists(ui: &mut Ui, document: &GffDocument, state: &mut WorldState) {
    let counts: Vec<(usize, usize)> = LISTS
        .iter()
        .enumerate()
        .map(|(at, (_, label))| match document.gff().root.field(label) {
            Some(GffValue::List(elements)) => (at, elements.len()),
            _ => (at, 0),
        })
        .collect();

    ui.horizontal_wrapped(|ui| {
        for (at, count) in &counts {
            let (name, _) = LISTS[*at];
            ui.selectable_value(&mut state.kind, *at, format!("{name} ({count})"));
        }
    });
    ui.separator();

    let (name, label) = LISTS[state.kind.min(LISTS.len() - 1)];
    let Some(GffValue::List(elements)) = document.gff().root.field(label) else {
        ui.label(format!("This module carries no {}.", name.to_lowercase()));
        return;
    };
    if elements.is_empty() {
        ui.label(format!("No {} here.", name.to_lowercase()));
        return;
    }

    let line = ui.text_style_height(&egui::TextStyle::Monospace) + 6.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, line, elements.len(), |ui, visible| {
            for at in visible {
                let element = &elements[at];
                ui.horizontal(|ui| {
                    // The address every other surface would name this by, so a
                    // change here is marked the same way it is in the tree.
                    let path = format!("{label}[{at}]");
                    if let Ok(parsed) = path.parse() {
                        if dirty::under(document, &parsed) {
                            crate::app::widgets::dirty_marker(ui);
                        }
                    }
                    ui.monospace(describe(element, at));
                    if let Some(at) = position(element) {
                        ui.weak(at);
                    }
                });
            }
        });
}

/// What the panel remembers between frames.
#[derive(Debug, Default)]
pub(crate) struct WorldState {
    /// The module being shown.
    pub(crate) showing: Option<ResRef>,
    /// Which object list is open, as an index into the table above.
    pub(crate) kind: usize,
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

    /// A module's state opens from inside its own nested archive.
    ///
    /// The save's archive holds an archive per module and the state is inside
    /// that, so this is a second level of nesting no other panel reaches.
    #[test]
    fn a_modules_state_opens_from_its_nested_archive() {
        let mut session = session("000008 - Game7");
        let module = session
            .save()
            .modules()
            .copied()
            .next()
            .expect("the fixture visited somewhere");

        let document = session
            .document(&git_of(module))
            .expect("the module's state opens");
        assert!(
            document.gff().root.field("Creature List").is_some(),
            "what opened is not a module's dynamic state"
        );
    }

    /// Every label the panel lists is one the schema declares, so a row cannot
    /// silently show nothing because the name is wrong.
    ///
    /// A mistyped label draws an empty list, which reads exactly like a module
    /// that genuinely holds none of that object.
    #[test]
    fn every_list_the_panel_names_is_one_the_state_declares() {
        let mut session = session("000008 - Game7");
        let active = session
            .save()
            .active_module()
            .expect("an active module")
            .module();
        let document = session.document(&git_of(active)).expect("it opens");

        let mut populated = 0;
        for (name, label) in LISTS {
            let found = document.gff().root.field(label);
            assert!(
                found.is_some(),
                "`{label}` for {name} is in no module's state"
            );
            assert!(
                matches!(found, Some(GffValue::List(_))),
                "`{label}` for {name} is not a list"
            );
            if matches!(found, Some(GffValue::List(elements)) if !elements.is_empty()) {
                populated += 1;
            }
        }
        assert!(
            populated > 5,
            "only {populated} lists hold anything, too few to have tested this"
        );
    }

    /// No two rows name the same list.
    ///
    /// Two labels pointing at one list shows it twice under different names,
    /// which reads as two kinds of object where there is one.
    #[test]
    fn no_two_rows_name_the_same_list() {
        let mut seen: Vec<&str> = LISTS.iter().map(|(_, label)| *label).collect();
        let before = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), before, "a label appears twice in the table");
    }

    /// A row says something even when the object carries no tag.
    #[test]
    fn a_row_without_a_tag_still_reads_as_something() {
        use rakata_formats::{gff_label, GffStruct};

        let mut tagged = GffStruct::new(0);
        tagged.push_field(gff_label!("Tag"), GffValue::String("sec_door_01".into()));
        assert_eq!(describe(&tagged, 3), "sec_door_01");

        // Nothing to go on falls back to the index rather than a blank.
        assert_eq!(describe(&GffStruct::new(0), 3), "[3]");

        // An empty tag is not a name, so it does not win over the fallback.
        let mut blank = GffStruct::new(0);
        blank.push_field(gff_label!("Tag"), GffValue::String(String::new()));
        assert_eq!(describe(&blank, 7), "[7]");
    }
}
