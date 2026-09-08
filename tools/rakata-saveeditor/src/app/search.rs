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
//! class of work. World scope over every visited module is a third tier again,
//! asked for rather than automatic, and cancellable: see [`Sweep`].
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

/// A world search, which reads one module file per draw.
///
/// Held across frames and stepped by [`world`], so the whole scan is spread
/// over as many frames as the save has module files. A slice is one file, which
/// is the smallest unit that leaves a document intact to scan.
///
/// It runs on the UI thread because it reads through the session's documents,
/// which is the only way to see the user's uncommitted edits and is what the
/// module header requires of every source here. Nothing else about it needs the
/// UI thread.
#[derive(Debug)]
pub(crate) struct Sweep {
    /// What it is looking for, folded the way [`scan`] expects.
    ///
    /// Its own copy, because the box stays typeable while a sweep runs.
    needle: String,
    /// Every module file, in the order the save lists them.
    files: Vec<DocumentId>,
    /// How far in, which is both the cursor and the progress.
    at: usize,
    /// The files this sweep opened that nothing else had open.
    ///
    /// Released when it ends, so a sweep does not leave a late-game save's
    /// modules parsed and resident behind it.
    opened: Vec<DocumentId>,
}

impl Sweep {
    /// A sweep over every module file the save carries.
    fn new(session: &SaveSession, needle: &str) -> Self {
        Self {
            needle: needle.trim().to_ascii_lowercase(),
            files: session
                .documents()
                .into_iter()
                .filter(DocumentId::is_module)
                .collect(),
            at: 0,
            opened: Vec::new(),
        }
    }

    /// How far along, as a fraction for a progress bar.
    fn progress(&self) -> f32 {
        if self.files.is_empty() {
            return 1.0;
        }
        // Saturating at `u16::MAX` files, past which the bar stops moving.
        // Both counts are file counts, so the ceiling is a save that visited
        // sixty-five thousand areas.
        let at = u16::try_from(self.at).unwrap_or(u16::MAX);
        let total = u16::try_from(self.files.len()).unwrap_or(u16::MAX);
        f32::from(at) / f32::from(total)
    }

    /// Scans the next file into `found`, and says whether that was the last.
    fn step(&mut self, session: &mut SaveSession, words: &Words, found: &mut Found) -> bool {
        let Some(id) = self.files.get(self.at).cloned() else {
            return true;
        };
        self.at += 1;
        let fresh = !session.holds(&id);
        // A module file that will not open is not a search failure, the same
        // as in session scope.
        if let Ok(document) = session.document(&id) {
            scan(&id, document, words, &self.needle, found);
            if fresh {
                self.opened.push(id);
            }
        }
        self.at >= self.files.len()
    }

    /// Puts back every file this sweep opened and nobody has edited.
    fn release(self, session: &mut SaveSession) {
        for id in &self.opened {
            session.release(id);
        }
    }
}

/// Where a hit lives, in terms of what the application has to do to show it.
///
/// Not a panel name. Taking somebody to a journal entry and taking them to a
/// global are different operations: one selects a tab, the other selects a tab
/// and sets that panel's filter so the variable is on screen among the several
/// hundred it lists.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Destination {
    /// The overview, which shows the handful of scalars it owns all at once.
    Overview,
    /// The journal, on one quest.
    ///
    /// Carries the address because the journal lists every quest and does not
    /// filter: arriving on the tab leaves somebody looking at forty rows for
    /// the one they asked for.
    Journal(GffPath),
    /// The globals panel, filtered to one variable.
    Globals(String),
    /// The party panel, on one companion's slot.
    Party(usize),
    /// The inventory panel, filtered to one item.
    Inventory(String),
    /// The raw tree, pointed at a document and scrolled to an address.
    ///
    /// The fallback, and the common case. Most of what a save holds has no
    /// typed panel, and the tree can show any of it.
    Raw(DocumentId, GffPath),
}

/// The row a jump sent somebody to.
///
/// Setting a tab is enough for the panels that show one thing or that filter
/// down to it. It is not enough for a list: the journal draws every quest and
/// the tree draws thousands of rows, and arriving at the top of either leaves
/// the user doing the search again by eye.
///
/// So a panel drawing rows asks whether each is the one, and tints it. Held
/// rather than flashed, because a highlight that fades is a timer, and a timer
/// read against a frame loop is what split a drag into a hundred undo entries.
/// A new jump replaces it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Landing {
    id: DocumentId,
    at: GffPath,
    /// Whether the panel has already scrolled to it.
    ///
    /// The scroll is the one part that must happen once: repeating it every
    /// frame would drag the view back each time the user scrolled away.
    scrolled: bool,
}

impl Landing {
    /// Whether this row is the one somebody was sent to.
    pub(super) fn marks(&self, id: &DocumentId, at: &GffPath) -> bool {
        self.id == *id && self.at == *at
    }

    /// Whether this row still needs scrolling into view, claiming it if so.
    ///
    /// Answers `true` once per landing, for the panel that draws the row.
    pub(super) fn take_scroll(&mut self, id: &DocumentId, at: &GffPath) -> bool {
        if self.scrolled || !self.marks(id, at) {
            return false;
        }
        self.scrolled = true;
        true
    }
}

/// What a destination marks, for the panel that will draw it.
///
/// `None` where the destination needs no marking: a filter has already reduced
/// the panel to the one row, or the panel shows a handful of fields at once.
pub(super) fn landing(going: &Destination) -> Option<Landing> {
    let (id, at) = match going {
        Destination::Journal(at) => (DocumentId::party_table(), at.clone()),
        Destination::Raw(id, at) => (id.clone(), at.clone()),
        Destination::Overview
        | Destination::Globals(_)
        | Destination::Party(_)
        | Destination::Inventory(_) => return None,
    };
    Some(Landing {
        id,
        at,
        scrolled: false,
    })
}

/// Which panel owns a hit, and what it needs set to have the hit on screen.
///
/// The typed panels are named where one really shows the field, and everything
/// else goes to the tree. Sending somebody to a panel that does not show what
/// they clicked would be worse than the tree, which at least shows the thing.
fn destination(hit: &Hit) -> Destination {
    // Through the session's own recogniser rather than by comparing filenames
    // here. The names live in one place, so a file this does not recognise is
    // one no panel could open either, instead of the two disagreeing quietly.
    let tree = || Destination::Raw(hit.id.clone(), hit.at.clone());
    let route = hit.at.to_string();
    match hit.id.well_known() {
        Some(WellKnown::Globals) => Destination::Globals(hit.what.clone()),
        Some(WellKnown::Metadata) => Destination::Overview,
        Some(WellKnown::PartyTable) => {
            if route.starts_with("JNL_Entries") {
                Destination::Journal(hit.at.clone())
            } else if let Some(slot) = index_in(&route, "PT_AVAIL_NPCS") {
                Destination::Party(slot)
            } else if matches!(route.as_str(), "PT_GOLD" | "PT_XP_POOL" | "PT_CHEAT_USED") {
                Destination::Overview
            } else {
                // The party table holds a great deal no panel shows.
                tree()
            }
        }
        // Filtered on the value rather than the label, because the label is
        // `TemplateResRef` on every row and the value is the item.
        Some(WellKnown::Stash) => Destination::Inventory(hit.value.clone()),
        Some(WellKnown::Companion(slot)) => Destination::Party(slot),
        None => tree(),
    }
}

/// The list index in a route like `PT_AVAIL_NPCS[3].PT_NPC_AVAIL`.
fn index_in(route: &str, list: &str) -> Option<usize> {
    let rest = route.strip_prefix(list)?.strip_prefix('[')?;
    let (digits, _) = rest.split_once(']')?;
    digits.parse().ok()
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
    /// A world search, while one is running.
    sweep: Option<Sweep>,
    /// Whether the modules have been searched for what is in the box.
    ///
    /// So the offer to search them does not come back the moment a sweep
    /// finishes, which would read as the sweep having done nothing.
    swept: bool,
}

/// The world tier: the offer to search the modules, or a sweep in progress.
///
/// Steps the sweep one file per draw. The repaint request is what keeps frames
/// coming while nobody is touching the mouse, since egui otherwise redraws only
/// on input and the sweep would stall on its first file.
fn world(ui: &mut egui::Ui, session: &mut SaveSession, words: &Words, state: &mut SearchState) {
    if let Some(mut sweep) = state.sweep.take() {
        let done = sweep.step(session, words, &mut state.found);
        ui.horizontal(|ui| {
            ui.add(
                egui::ProgressBar::new(sweep.progress())
                    .desired_width(200.0)
                    .text(format!("module {} of {}", sweep.at, sweep.files.len())),
            );
            if ui.button("Stop").clicked() {
                // The hits from the files it did reach are kept.
                state.swept = true;
                sweep.release(session);
                return;
            }
            if done {
                state.swept = true;
                sweep.release(session);
                return;
            }
            state.sweep = Some(sweep);
        });
        ui.ctx().request_repaint();
        ui.separator();
        return;
    }

    if state.swept {
        return;
    }
    ui.horizontal(|ui| {
        if ui.button("Search the visited modules").clicked() {
            state.sweep = Some(Sweep::new(session, &state.needle));
        }
        ui.weak("Every area the player has been in, which takes a moment.");
    });
    ui.separator();
}

/// Draws the search window, if it is open.
pub(super) fn render(
    ctx: &egui::Context,
    session: &mut SaveSession,
    words: &Words,
    state: &mut SearchState,
) -> Option<Destination> {
    if !state.open {
        return None;
    }
    let mut going = None;
    let mut open = state.open;
    egui::Window::new("Find")
        .open(&mut open)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let box_ = crate::app::widgets::find_bar(ui, &mut state.needle);
                // Focused on the frame the window appears, so ctrl-F is one
                // action rather than a keystroke followed by a click.
                if state.scanned.is_empty() && state.needle.is_empty() {
                    box_.request_focus();
                }
            });
            ui.weak(
                "The sidecars, the stash and the companions. The raw tree has its \
                 own find, and the visited modules are a button below.",
            );
            ui.separator();

            // Rescanned when the text changes rather than per frame. The
            // sources are small, but a scan per frame is a scan per frame.
            if state.needle != state.scanned {
                state.found = run(session, words, &state.needle);
                state.scanned = state.needle.clone();
                // A sweep carries the needle it started with, so one still
                // running would file its hits under the new text.
                if let Some(sweep) = state.sweep.take() {
                    sweep.release(session);
                }
                state.swept = false;
            }

            if state.needle.trim().is_empty() {
                ui.label("Type to search.");
                return;
            }

            world(ui, session, words, state);

            if state.found.hits.is_empty() {
                ui.label(if state.swept {
                    "Nothing in this save matches that."
                } else {
                    "Nothing outside the modules matches that."
                });
                return;
            }
            if state.found.hidden > 0 {
                ui.colored_label(
                    crate::app::widgets::NOTE,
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
                        .num_columns(4)
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("Field");
                            ui.label("Value");
                            ui.label("Where");
                            ui.label("");
                            ui.end_row();
                            for hit in &state.found.hits {
                                ui.label(&hit.what);
                                ui.monospace(&hit.value);
                                // The address as well as the file, because it
                                // is what the tree navigates to and what a bug
                                // report can be written against.
                                ui.monospace(format!("{} {}", hit.id, hit.at));
                                if ui.button("Go").clicked() {
                                    going = Some(destination(hit));
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    state.open = open;
    // Closed on a jump, because the window sits over the panel it just sent
    // somebody to.
    if going.is_some() {
        state.open = false;
    }
    going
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
    use rakata_formats::GffValue;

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

    /// A landing marks its own row and no other.
    #[test]
    fn a_landing_marks_one_row() {
        let at = "JNL_Entries[3].JNL_State"
            .parse::<GffPath>()
            .expect("an address");
        let landing = super::landing(&Destination::Journal(at.clone())).expect("a journal marks");

        assert!(landing.marks(&DocumentId::party_table(), &at));
        assert!(
            !landing.marks(
                &DocumentId::party_table(),
                &"JNL_Entries[4].JNL_State".parse().expect("an address")
            ),
            "the neighbouring quest was marked too"
        );
        assert!(
            !landing.marks(&DocumentId::metadata(), &at),
            "the same address in another file was marked"
        );
    }

    /// The scroll happens once, and the tint goes on lasting.
    ///
    /// Split for a reason: scrolling every frame would drag the view back each
    /// time the user scrolled away from where they were sent, and a tint that
    /// stopped with the scroll would leave them looking at an unmarked row.
    #[test]
    fn the_scroll_is_claimed_once_and_the_mark_is_not() {
        let at = "JNL_Entries[3].JNL_State"
            .parse::<GffPath>()
            .expect("an address");
        let mut landing = super::landing(&Destination::Journal(at.clone())).expect("a landing");
        let id = DocumentId::party_table();

        assert!(
            landing.take_scroll(&id, &at),
            "the first frame did not scroll"
        );
        assert!(!landing.take_scroll(&id, &at), "it scrolled again");
        assert!(landing.marks(&id, &at), "the mark stopped with the scroll");
    }

    /// A destination a filter already reduces to one row marks nothing.
    ///
    /// Globals and inventory set their panel's own find box, so the row is the
    /// only one drawn and a tint would be noise. Overview shows its fields all
    /// at once.
    #[test]
    fn a_filtered_destination_marks_nothing() {
        for going in [
            Destination::Overview,
            Destination::Globals("K_STAR_MAP".to_owned()),
            Destination::Party(3),
            Destination::Inventory("g_w_lghtsbr01".to_owned()),
        ] {
            assert!(
                super::landing(&going).is_none(),
                "{going:?} marks a row it does not need to"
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

    /// Runs a sweep to the end, one step at a time.
    fn sweep_through(session: &mut SaveSession, words: &Words, needle: &str) -> (Sweep, Found) {
        let mut sweep = Sweep::new(session, needle);
        let mut found = Found::default();
        while !sweep.step(session, words, &mut found) {}
        (sweep, found)
    }

    /// The sweep reaches what session scope cannot.
    ///
    /// A sweep wired to the wrong source list would return the sidecars again
    /// and look like it worked, since every hit it drew would be a real hit.
    #[test]
    fn a_sweep_finds_what_session_scope_never_sees() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        // A label carried by placed objects and by nothing in the sidecars.
        let session_scope = run(&mut session, &words, "bearing");
        assert!(
            session_scope.hits.is_empty(),
            "the needle is not module-only, so this proves nothing"
        );

        let (_, found) = sweep_through(&mut session, &words, "bearing");
        assert!(
            !found.hits.is_empty(),
            "the sweep found nothing the session scan missed"
        );
        assert!(
            found.hits.iter().all(|hit| hit.id.is_module()),
            "a sweep returned a hit outside the modules"
        );

        // The needle arrives from the box as typed and `scan` compares against
        // a folded one, so an unfolded sweep returns nothing and reads as a
        // save that does not carry the thing.
        let (_, shouted) = sweep_through(&mut session, &words, "  BEARING ");
        assert_eq!(
            shouted.hits.len(),
            found.hits.len(),
            "the sweep is case sensitive while the keystroke scan is not"
        );
    }

    /// Every file a sweep opened is put back, and every file that was already
    /// open stays open.
    ///
    /// Failing the first half leaves every visited module parsed and resident
    /// after one search. Failing the second releases the document the world
    /// panel is drawing from, so it reparses a module every frame.
    #[test]
    fn a_sweep_puts_back_only_what_it_opened() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let held = session
            .documents()
            .into_iter()
            .find(|id| id.is_module())
            .expect("the fixture visited somewhere");
        session.document(&held).expect("it opens");

        let (sweep, _) = sweep_through(&mut session, &words, "bearing");
        assert!(
            sweep.opened.len() > 1,
            "the sweep opened {} files, too few to have swept",
            sweep.opened.len()
        );
        assert!(
            !sweep.opened.contains(&held),
            "a file that was already open was recorded as this sweep's to release"
        );
        sweep.release(&mut session);

        assert!(session.holds(&held), "the open document was released");
        let still: Vec<String> = session
            .documents()
            .into_iter()
            .filter(|id| id.is_module() && *id != held && session.holds(id))
            .map(|id| id.to_string())
            .collect();
        assert!(still.is_empty(), "left open after the sweep: {still:?}");
    }

    /// An edited module survives the release.
    ///
    /// The sweep opens a document, the user edits it while the sweep is still
    /// running, and the release at the end would drop the edit with nothing
    /// said. Reopening gives back the file as it was, so the change is gone.
    #[test]
    fn a_sweep_does_not_release_a_module_that_was_edited() {
        let mut session = session("000008 - Game7");
        let words = Words::build();

        let mut sweep = Sweep::new(&session, "bearing");
        let mut found = Found::default();
        sweep.step(&mut session, &words, &mut found);
        let touched = sweep
            .opened
            .first()
            .cloned()
            .expect("the first step opened a file");

        let document = session.document(&touched).expect("it is open");
        let at = document
            .gff()
            .root
            .walk()
            .find_map(|(at, value)| matches!(value, GffValue::Int32(_)).then_some(at))
            .expect("a module file carries an integer somewhere");
        let at = at.to_string();
        document.set(&at, 4321_i32).expect("the address resolves");

        while !sweep.step(&mut session, &words, &mut found) {}
        sweep.release(&mut session);

        assert!(
            session.holds(&touched),
            "the sweep released a document carrying an edit"
        );
        assert_eq!(
            session.document(&touched).expect("still open").get(&at),
            Ok(&GffValue::Int32(4321)),
            "the edit did not survive the sweep"
        );
    }
}
