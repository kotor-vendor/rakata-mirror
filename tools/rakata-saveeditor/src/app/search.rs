//! Finding a field without knowing which panel it lives on.
//!
//! # The problem this is the direct answer to
//!
//! Both reference editors make you already know where a thing is. Finding a
//! field means knowing which of five tree levels carries it, and neither tool
//! has search anywhere. It is also the answer to the vocabulary problem:
//! somebody reading a decade-old thread that says "set `GoodEvil` to 100" types
//! that and lands on the control, whatever this editor happens to label it.
//!
//! # Session scope only
//!
//! The four sidecars, the stash and the companion snapshots. All small, all
//! already open or cheap to open, so this runs on every keystroke.
//!
//! The raw tree gets its own find over whatever document it is showing, and it
//! is deliberately not part of this: that document may be the module GIT with
//! 27,715 values under it, and scanning that per keystroke is not the same
//! class of work. World scope over every visited module's GIT is a third tier
//! again, explicit and cancellable.
//!
//! # Through documents, not the mount
//!
//! The mount describes the save as it was opened and never re-reads, so a
//! search over it would return values from before the edits the user just made
//! and offer to navigate to them. Every source here reads the same document the
//! panels write through. The mount is asked only which companion slots exist,
//! which no edit changes.
//!
//! # One scan answers all three questions
//!
//! A hit can be a field somebody named, an address they pasted, or a value they
//! remember. Walking a document and asking [`Words::of`] at each node covers
//! all three without a reverse index: the population is small enough to scan,
//! so the question stays "what is this called" rather than "what is called
//! this".
//!
//! Globals are the exception and are decoded rather than walked, because the
//! file holds them as four packed blobs and a walk would find bytes where the
//! user is looking for a variable.

use rakata_formats::{GffDocument, GffPath};
use rakata_save::globalvars::GlobalVars;

use crate::app::review::render_value;
use crate::app::wording::Words;
use crate::session::{DocumentId, SaveSession, WellKnown};

/// How many hits one file contributes before the rest are counted instead.
///
/// Per file rather than per search, and that is the whole point. A single
/// budget spent in document order lets a common needle fill up on the first
/// file and stop, so the later ones are never opened: the user is told they are
/// seeing the first two hundred matches when they are seeing everything from
/// one file and nothing from the other eleven. Capping each file means every
/// file is represented and the overflow is a number rather than a silence.
const MOST_PER_FILE: usize = 50;

/// One thing a search found.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Hit {
    /// The file it is in.
    pub id: DocumentId,
    /// Where in that file, which is what navigating to it will use.
    pub at: GffPath,
    /// What this editor calls it, or the engine spelling where it has no word.
    pub what: String,
    /// What it holds, rendered the way a review row renders a value.
    pub value: String,
}

/// What a search found, and how much it is not showing.
#[derive(Debug, Default)]
pub(crate) struct Found {
    pub(super) hits: Vec<Hit>,
    /// Matches found and left out, because their file had more than
    /// [`MOST_PER_FILE`].
    ///
    /// A count rather than a flag, so the user is told the size of what they
    /// are not seeing and can judge whether to narrow the search.
    pub(super) hidden: usize,
}

/// Everything in session scope matching `needle`.
///
/// Empty for an empty needle rather than everything, because a search box that
/// has not been typed in is not a request for the whole save.
pub(crate) fn run(session: &mut SaveSession, words: &Words, needle: &str) -> Found {
    let needle = needle.trim().to_ascii_lowercase();
    let mut found = Found::default();
    if needle.is_empty() {
        return found;
    }

    // Everything the save holds except a module's state, which is world scope
    // and its own tier. Enumerated rather than named, so a save carrying an
    // unusual resource is searched rather than skipped: naming the files by
    // hand left the faction table openable in the tree and invisible here.
    let sources: Vec<DocumentId> = session
        .documents()
        .into_iter()
        .filter(|id| !id.is_module())
        .collect();

    for id in sources {
        // The globals file holds four packed blobs, so walking it finds bytes
        // where the user is looking for a variable by name.
        if id.well_known() == Some(WellKnown::Globals) {
            globals(session, &needle, &mut found);
            continue;
        }
        // A source that will not open is not a search failure. A save carries
        // slots with no snapshot and that is ordinary.
        let Ok(document) = session.document(&id) else {
            continue;
        };
        scan(&id, document, words, &needle, &mut found);
    }

    found
}

/// Adds a hit, or counts it as one this file has no room for.
fn offer(found: &mut Found, taken: &mut usize, hit: Hit) {
    if *taken >= MOST_PER_FILE {
        found.hidden += 1;
        return;
    }
    *taken += 1;
    found.hits.push(hit);
}

/// Every node of one document, matched three ways.
fn scan(id: &DocumentId, document: &GffDocument, words: &Words, needle: &str, found: &mut Found) {
    let mut taken = 0;
    for (at, value) in document.gff().root.walk() {
        let what = words
            .of(document, &at)
            .map_or_else(|| last_label(&at), str::to_owned);
        let rendered = render_value(value);
        let matched = what.to_ascii_lowercase().contains(needle)
            || rendered.to_ascii_lowercase().contains(needle)
            || at.to_string().to_ascii_lowercase().contains(needle);
        if !matched {
            continue;
        }
        offer(
            found,
            &mut taken,
            Hit {
                id: id.clone(),
                at,
                what,
                value: rendered,
            },
        );
    }
}

/// The globals, decoded rather than walked.
///
/// The file keeps them as four packed blobs, so a walk finds bytes where the
/// user is looking for a variable by name. A location renders and is not
/// matched on its value, matching the panel, which does not offer one to edit.
fn globals(session: &mut SaveSession, needle: &str, found: &mut Found) {
    let id = DocumentId::globals();
    let Ok(document) = session.document(&id) else {
        return;
    };
    let Ok(globals) = document.view::<GlobalVars>() else {
        return;
    };
    let mut taken = 0;
    for (kind, name) in globals.names() {
        let Some(value) = globals.value(kind, name) else {
            continue;
        };
        let rendered = value.to_string();
        if !name.to_ascii_lowercase().contains(needle)
            && !rendered.to_ascii_lowercase().contains(needle)
        {
            continue;
        }
        offer(
            found,
            &mut taken,
            Hit {
                // The address a global lives at is the packed block, which is
                // not where the user wants to be taken. A jump to one sets the
                // globals panel's filter instead.
                id: id.clone(),
                at: GffPath::default(),
                what: name.to_owned(),
                value: rendered,
            },
        );
    }
}

/// The search surface, and what was typed into it.
///
/// Not a tab, for the reason change review is not one: it is a thing you do
/// while looking at a panel rather than a place you go instead of one.
#[derive(Debug, Default)]
pub(crate) struct SearchState {
    /// Whether the window is up.
    pub(crate) open: bool,
    needle: String,
    found: Found,
    /// What the results were computed from, so a scan runs on a change rather
    /// than on every frame the window is open.
    scanned: String,
}

/// Draws the search window, if it is open.
pub(super) fn render(
    ctx: &egui::Context,
    session: &mut SaveSession,
    words: &Words,
    state: &mut SearchState,
) {
    if !state.open {
        return;
    }
    let mut open = state.open;
    egui::Window::new("Find")
        .open(&mut open)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            let box_ = ui.text_edit_singleline(&mut state.needle);
            // Focused on the frame the window appears, so ctrl-F is one action
            // rather than a keystroke followed by a click.
            if state.scanned.is_empty() && state.needle.is_empty() {
                box_.request_focus();
            }
            ui.label(
                "The four sidecars, the stash and the companions. The raw tree has \
                 its own find, and the modules are not searched yet.",
            );
            ui.separator();

            // Rescanned when the text changes rather than per frame. The
            // sources are small, but a scan per frame is a scan per frame.
            if state.needle != state.scanned {
                state.found = run(session, words, &state.needle);
                state.scanned = state.needle.clone();
            }

            if state.needle.trim().is_empty() {
                ui.label("Type to search.");
                return;
            }
            if state.found.hits.is_empty() {
                ui.label("Nothing in this save matches that.");
                return;
            }
            if state.found.hidden > 0 {
                ui.colored_label(
                    egui::Color32::from_rgb(0xC0, 0x90, 0x30),
                    format!(
                        "{} more matches in files that had over {MOST_PER_FILE}. \
                         Narrow the search to see them.",
                        state.found.hidden
                    ),
                );
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(400.0)
                .show(ui, |ui| {
                    egui::Grid::new("search-hits")
                        .num_columns(3)
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("Field");
                            ui.label("Value");
                            ui.label("Where");
                            ui.end_row();
                            for hit in &state.found.hits {
                                ui.label(&hit.what);
                                ui.monospace(&hit.value);
                                // The address as well as the file, because it
                                // is what the tree navigates to and what a bug
                                // report can be written against.
                                ui.monospace(format!("{} {}", hit.id, hit.at));
                                ui.end_row();
                            }
                        });
                });
        });
    state.open = open;
}

/// The last label of a path, which is the engine's name for the field.
fn last_label(at: &GffPath) -> String {
    match at.segments().last() {
        Some(rakata_formats::GffPathSegment::Field(label)) => label.as_str().to_owned(),
        // An index-terminated path names a list element, which has no label of
        // its own. The whole address reads better than nothing.
        _ => at.to_string(),
    }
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

    /// Nothing typed finds nothing, rather than the whole save.
    #[test]
    fn an_empty_needle_finds_nothing() {
        let mut session = session("000008 - Game7");
        let words = Words::build();
        assert!(run(&mut session, &words, "   ").hits.is_empty());
    }

    /// The word this editor chose finds the field, which is the vocabulary
    /// problem this exists for: nobody types `PT_GOLD`.
    #[test]
    fn the_editors_own_word_finds_the_field() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let found = run(&mut session, &words, "credits");
        let hit = found
            .hits
            .iter()
            .find(|hit| hit.at.to_string() == "PT_GOLD")
            .expect("`Credits` did not find the purse");
        assert_eq!(hit.what, "Credits");
    }

    /// And so does the engine spelling, so a forum post works either way.
    #[test]
    fn the_engine_spelling_finds_the_same_field() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let by_label = run(&mut session, &words, "PT_GOLD");
        assert!(
            by_label.hits.iter().any(|hit| hit.what == "Credits"),
            "the engine spelling did not find the purse"
        );
    }

    /// A value somebody remembers finds the field holding it.
    #[test]
    fn a_value_finds_what_holds_it() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let gold: u32 = session
            .document(&DocumentId::party_table())
            .expect("a party table")
            .get_as("PT_GOLD")
            .expect("a purse");

        let found = run(&mut session, &words, &gold.to_string());
        assert!(
            found.hits.iter().any(|hit| hit.at.to_string() == "PT_GOLD"),
            "searching for the purse's own value did not find the purse"
        );
    }

    /// A global is found by name, which a walk of the file could not do
    /// because the file holds them packed.
    #[test]
    fn a_global_is_found_by_its_name() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let name = {
            let document = session
                .document(&DocumentId::globals())
                .expect("a globals sidecar");
            let globals = document.view::<GlobalVars>().expect("a globals table");
            globals
                .booleans
                .iter()
                .find(|global| !global.name.is_empty())
                .map(|global| global.name.clone())
                .expect("the fixture carries booleans")
        };

        let found = run(&mut session, &words, &name);
        assert!(
            found.hits.iter().any(|hit| hit.what == name),
            "a global was not found by its own name"
        );
    }

    /// Search reads the document rather than the mount, so it finds the value
    /// the user just typed rather than the one the file was opened with.
    ///
    /// The mount never re-reads. A search over it would list the old value and
    /// offer to navigate to it, which is worse than not finding it: the user
    /// would conclude their edit did not land.
    #[test]
    fn an_edited_value_is_the_one_found() {
        let mut session = session("000008 - Game7");
        let words = Words::build();
        let id = DocumentId::party_table();

        let before: u32 = session
            .document(&id)
            .expect("a party table")
            .get_as("PT_GOLD")
            .expect("a purse");
        let after = before.wrapping_add(4321);
        session
            .document(&id)
            .expect("a party table")
            .set("PT_GOLD", after)
            .expect("the address resolves");

        assert!(
            run(&mut session, &words, &after.to_string())
                .hits
                .iter()
                .any(|hit| hit.at.to_string() == "PT_GOLD"),
            "the edited value was not findable"
        );
        assert!(
            !run(&mut session, &words, &before.to_string())
                .hits
                .iter()
                .any(|hit| hit.at.to_string() == "PT_GOLD"),
            "the value the file was opened with was still being offered"
        );
    }

    /// Search covers every non-module document the tree can open.
    ///
    /// The two used to decide separately what a save contains: the tree
    /// enumerated and this named five files, so `repute` was a file you could
    /// open in the tree and could not find. Both now read one enumeration, and
    /// this fails if either grows its own idea again.
    #[test]
    fn every_openable_document_is_searched() {
        let mut session = session("000008 - Game7");
        let expected: Vec<DocumentId> = session
            .documents()
            .into_iter()
            .filter(|id| !id.is_module())
            .collect();
        assert!(
            expected.len() > 5,
            "the fixture holds only {} searchable documents, so this proves little",
            expected.len()
        );

        // A needle every GFF answers, so a document that is scanned at all
        // shows up. `repute` is the one this exists for.
        let words = Words::build();
        let mut reached: Vec<DocumentId> = run(&mut session, &words, "e")
            .hits
            .into_iter()
            .map(|hit| hit.id)
            .collect();
        reached.dedup();

        for id in &expected {
            assert!(
                reached.contains(id) || session.document(id).is_err(),
                "{id} can be opened in the tree and is never searched"
            );
        }
    }

    /// A flood is capped per file, and every file still gets a look.
    ///
    /// The property a single budget did not have: spent in document order, it
    /// filled on the first file and returned, so the rest were never opened and
    /// the user was told they were seeing the first of the matches.
    #[test]
    fn a_flood_is_capped_per_file_rather_than_per_search() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let found = run(&mut session, &words, "e");
        assert!(found.hidden > 0, "a one-letter needle left nothing out");

        let mut per_file: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for hit in &found.hits {
            *per_file.entry(hit.id.to_string()).or_default() += 1;
        }
        assert!(
            per_file.values().all(|count| *count <= MOST_PER_FILE),
            "one file went over its share: {per_file:?}"
        );
        assert!(
            per_file.len() > 1,
            "only {:?} was reached, so later files were never searched",
            per_file.keys().collect::<Vec<_>>()
        );
    }
}
