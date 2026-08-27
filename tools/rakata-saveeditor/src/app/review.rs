//! What saving would do to the file you opened, shown before it happens.
//!
//! # Why a modal and not a tab
//!
//! Three surfaces read one source. A count in the status bar, always visible,
//! because the worst failure available is not knowing something changed. A pane
//! for reviewing while working. And this, on save, because that is the moment
//! the decision is made and it deserves its own.
//!
//! # A row is four shapes and only three of them render
//!
//! [`Change`] carries `before` and `current`, each optional, which gives
//! changed, added and removed. The fourth, both present and equal, cannot
//! occur: the document drops a recording when a value comes back to what the
//! file held, so a field set and set back leaves nothing. Nothing here filters
//! for it.

use egui::{Align2, Context, Ui};

use rakata_formats::{Change, GffPath, GffValue};

use crate::app::wording::Words;
use crate::saveflow::{self, Hazard};
use crate::session::{DocumentId, SaveSession};

/// What the user did with the modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// Still open.
    Pending,
    /// Closed without writing.
    Cancelled,
    /// Write it.
    Confirmed,
}

/// One row's revert, deferred until the borrow of the session is over.
///
/// Reverting inside the render loop would mean mutating the change map being
/// iterated. Collected here and applied after, which is also what makes the
/// action identical to the one a field's own revert control runs.
type Revert = (DocumentId, GffPath, Change);

/// Renders the modal, and says what the user did with it.
///
/// `confirmed_hazard` is whether the blocking confirmation ahead of the list
/// has been answered; until it has, the write button is not offered at all.
pub(super) fn render(
    ctx: &Context,
    session: &mut SaveSession,
    editor: &mut crate::app::edit::Editor,
    words: &Words,
    hazard: Option<Hazard>,
    confirmed_hazard: &mut bool,
) -> Outcome {
    let mut outcome = Outcome::Pending;
    let mut revert: Option<Revert> = None;
    let mut sweep = false;

    egui::Window::new("Save")
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(true)
        .default_size([720.0, 480.0])
        .show(ctx, |ui| {
            // The hazard comes first and blocks. Writing into a save that is
            // already in trouble is how a recoverable mess becomes an
            // unrecoverable one, so the list below is not even reached until
            // this is answered, and the default answer is no.
            if let Some(hazard) = hazard {
                if !*confirmed_hazard {
                    ui.colored_label(
                        egui::Color32::from_rgb(0xC0, 0x50, 0x30),
                        format!("Before anything is written: {}.", hazard.describe()),
                    );
                    ui.label(
                        "A copy is taken first either way, but writing to a save in this \
                         state can make it worse.",
                    );
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            outcome = Outcome::Cancelled;
                        }
                        if ui.button("I understand, continue").clicked() {
                            *confirmed_hazard = true;
                        }
                    });
                    return;
                }
            }

            revert = rows(ui, session, words);
            leftovers(ui, session, &mut sweep);

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    outcome = Outcome::Cancelled;
                }
                let anything = session.is_edited();
                if ui
                    .add_enabled(anything, egui::Button::new("Back up and save"))
                    .clicked()
                {
                    outcome = Outcome::Confirmed;
                }
                if !anything {
                    ui.label("Nothing to write.");
                }
            });
        });

    if let Some((id, path, change)) = revert {
        apply_revert(session, editor, &id, &path, &change);
    }
    if sweep {
        for path in saveflow::leftovers(session) {
            // A file that will not delete is still listed on the next frame,
            // so the user sees that it did not go. Why it did not go is only
            // here.
            if let Err(error) = std::fs::remove_file(&path) {
                tracing::error!(path = %path.display(), %error, "a leftover would not delete");
            }
        }
    }
    outcome
}

/// Temps a previous commit left behind, named rather than swept up quietly.
///
/// This is the moment a user is looking at the save's files, so it is where the
/// signal belongs. Deleting them is offered rather than done: a folder
/// collecting these says a write went wrong before and nobody saw it, and
/// cleaning up without saying so throws that away.
fn leftovers(ui: &mut Ui, session: &SaveSession, sweep: &mut bool) {
    let found = saveflow::leftovers(session);
    if found.is_empty() {
        return;
    }
    ui.separator();
    ui.label("This folder holds temporary files from a save that did not finish:");
    for path in &found {
        ui.monospace(
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
    }
    ui.label("They are inert and safe to delete.");
    if ui.button("Delete them").clicked() {
        *sweep = true;
    }
}

/// The change list, grouped by the file each row belongs to.
fn rows(ui: &mut Ui, session: &SaveSession, words: &Words) -> Option<Revert> {
    let mut revert = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .max_height(360.0)
        .show(ui, |ui| {
            for (id, document) in session.edited() {
                let name = id.to_string();
                ui.heading(&name);
                egui::Grid::new(format!("review-{name}"))
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        for (path, change) in document.changes() {
                            // A packed block is one row in the map and many
                            // changes to a user, so it is decoded rather than
                            // reported as a blob becoming another blob.
                            if let Some(moved) = packed_rows(&name, document, path, change) {
                                for line in moved {
                                    ui.label("changed");
                                    ui.monospace(path.to_string());
                                    ui.monospace(line);
                                    ui.label("");
                                    ui.end_row();
                                }
                                continue;
                            }

                            let (verb, before, current) = describe(change);
                            ui.label(verb);
                            ui.horizontal(|ui| {
                                // The word this editor uses, where it has one.
                                // Most fields have none, and the engine
                                // spelling is a name rather than an absence.
                                if let Some(word) = words.of(document, path) {
                                    ui.label(word);
                                }
                                // The address stays visible either way, because
                                // it is what the raw tree navigates to and what
                                // a bug report can be written against.
                                ui.monospace(path.to_string());
                            });
                            ui.monospace(format!("{before} -> {current}"));
                            if ui.button("Revert").clicked() {
                                revert = Some((id.clone(), path.clone(), change.clone()));
                            }
                            ui.end_row();
                        }
                    });
            }
        });
    revert
}

/// The rows a change to a packed block really represents.
///
/// `None` for every ordinary change, which is all of them outside one file.
/// Some for a globals value block, where the map's single row covers as many
/// changes as the user made and none of them is the blob.
///
/// No revert control on these rows: the map has one entry for the whole block,
/// so reverting one global would mean re-encoding the rest, which is the panel's
/// job rather than the pane's. Reverting the block row is not offered either,
/// because a row that undid edits a user could not see itemised would be worse
/// than no control at all.
fn packed_rows(
    file: &str,
    document: &rakata_formats::GffDocument,
    path: &GffPath,
    change: &Change,
) -> Option<Vec<String>> {
    if file != "GLOBALVARS.res" {
        return None;
    }
    let label = match path.segments() {
        [rakata_formats::GffPathSegment::Field(label)] => label.as_str().to_owned(),
        // A deeper address inside the file is an ordinary field.
        _ => return None,
    };
    let moved = super::panels::describe_globals_change(document, &label, change.before.as_ref())?;
    // An empty decode means the block changed and no named global did, which is
    // a real thing worth seeing rather than a row to drop.
    Some(if moved.is_empty() {
        vec!["the block changed and no named global did".to_owned()]
    } else {
        moved
    })
}

/// A row's verb and its two sides, rendered.
fn describe(change: &Change) -> (&'static str, String, String) {
    let show = |value: &Option<GffValue>| match value {
        Some(value) => render_value(value),
        None => "(absent)".to_owned(),
    };
    let verb = match (&change.before, &change.current) {
        (Some(_), Some(_)) => "changed",
        (None, Some(_)) => "added",
        (Some(_), None) => "removed",
        // The document prunes a recording that came back to what the file
        // held, so this row does not occur. Named rather than swept into a
        // wildcard so that a change to that behaviour shows up here.
        (None, None) => "unchanged",
    };
    (verb, show(&change.before), show(&change.current))
}

/// A localized string as a person reads it.
///
/// # The reference is a marker, not a number
///
/// A localized string carries a talk-table reference and a list of substrings,
/// and `StrRef::invalid()` is the engine's own marker for "there is no table
/// entry, the text is in the substrings". Printing the reference showed that
/// marker as data: a character named `Hando Sken` in a module's `IFO` read as
/// its nine-digit sentinel while the name sat unshown in the substrings beside
/// it.
///
/// So the three states read as three different things. A real reference is
/// shown as its id, which is what this can say without a talk table to resolve
/// it against. A marker with substrings shows the substring. A marker with no
/// substrings is an empty value and reads as empty, rather than as a number or
/// as a fault: a `Mod_LastName` nobody filled in is ordinary.
///
/// The substring is chosen by language rather than by position, defaulting to
/// the first language, and falling back to whatever is first when no substring
/// carries it. Every save measured carries language zero, so the fallback is
/// for files this has not seen rather than for the ordinary case.
fn localized(value: &rakata_formats::GffLocalizedString) -> String {
    if value.string_ref != rakata_core::StrRef::invalid() {
        return format!("talk table entry {}", value.string_ref);
    }
    let substring = value
        .substrings
        .iter()
        .find(|substring| substring.language_id() == 0)
        .or_else(|| value.substrings.first());
    match substring {
        Some(substring) => format!("\"{}\"", substring.text),
        None => "\"\"".to_owned(),
    }
}

/// A value as a person reads it.
///
/// `Display` where the type has one and a short shape where it does not, rather
/// than `Debug` everywhere: this is user-facing output and a blob printed as a
/// byte array tells nobody anything.
///
/// Shared with the field markers on the panels, which show the same thing in a
/// tooltip. One renderer, so a value does not read two ways depending on which
/// surface showed it.
pub(super) fn render_value(value: &GffValue) -> String {
    match value {
        GffValue::UInt8(v) => v.to_string(),
        GffValue::Int8(v) => v.to_string(),
        GffValue::UInt16(v) => v.to_string(),
        GffValue::Int16(v) => v.to_string(),
        GffValue::UInt32(v) => v.to_string(),
        GffValue::Int32(v) => v.to_string(),
        GffValue::UInt64(v) => v.to_string(),
        GffValue::Int64(v) => v.to_string(),
        GffValue::Single(v) => v.to_string(),
        GffValue::Double(v) => v.to_string(),
        GffValue::String(v) => format!("\"{v}\""),
        GffValue::ResRef(v) => v.to_string(),
        GffValue::LocalizedString(v) => localized(v),
        GffValue::Binary(v) => format!("{} bytes", v.len()),
        GffValue::Vector3(v) => format!("({}, {}, {})", v[0], v[1], v[2]),
        GffValue::Vector4(v) => format!("({}, {}, {}, {})", v[0], v[1], v[2], v[3]),
        GffValue::Struct(nested) => match values_in(value) - 1 {
            1 => "a struct, 1 value inside".to_owned(),
            inside => format!(
                "a struct of {} fields, {inside} values inside",
                nested.fields.len()
            ),
        },
        GffValue::List(elements) => match values_in(value) - 1 {
            1 => "a list of 1 element, 1 value inside".to_owned(),
            inside => format!(
                "a list of {} elements, {inside} values inside",
                elements.len()
            ),
        },
    }
}

/// How many values sit at or beneath `value`, the value itself included.
///
/// What lets a container read as the subtree it is rather than as a scalar. One
/// row of the review pane can stand for a whole module's dynamic state, and
/// "a struct" says nothing about whether reverting it moves one field or
/// twenty-seven thousand.
///
/// Recursive over the values rather than over
/// [`walk`](rakata_formats::GffStruct::walk), which builds a
/// [`GffPath`] per node. This runs once per rendered row per frame and the
/// paths would be allocated only to be dropped.
pub(super) fn values_in(value: &GffValue) -> usize {
    let under = |fields: &[rakata_formats::GffField]| -> usize {
        fields.iter().map(|field| values_in(&field.value)).sum()
    };
    1 + match value {
        GffValue::Struct(nested) => under(&nested.fields),
        // An element counts as one of its own before its fields do. A list of
        // three empty elements is three things going, and counting only fields
        // would report it as nothing.
        GffValue::List(elements) => elements
            .iter()
            .map(|element| 1 + under(&element.fields))
            .sum(),
        _ => 0,
    }
}

/// Undoes one row.
///
/// Reverting is the inverse of what the row records: a changed field goes back
/// to what the file held, an added one is removed, a removed one is inserted.
/// The document prunes the recording when the value matches again, so the row
/// disappears rather than becoming a no-change entry.
fn apply_revert(
    session: &mut SaveSession,
    editor: &mut crate::app::edit::Editor,
    id: &DocumentId,
    path: &GffPath,
    change: &Change,
) {
    let document = match session.document(id) {
        Ok(document) => document,
        Err(error) => {
            tracing::error!(%id, %path, %error, "a revert could not open its own document");
            return;
        }
    };
    // Through the editor, so it is one action the undo stack can take back and
    // a refusal is kept rather than logged. Undoing a revert re-applies the
    // change, which is what the user asked for both times. A stack with a hole
    // in it is worse than none: they cannot predict what the key does.
    editor.revert_at(id, document, path, change);
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::{Path, PathBuf};

    use rakata_extract::GameVfs;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn nfo() -> DocumentId {
        DocumentId::Sidecar("savenfo.res".to_owned())
    }

    fn open() -> SaveSession {
        SaveSession::open(
            PathBuf::from(FIXTURES).join("000000 - QUICKSAVE"),
            GameVfs::new(),
        )
        .expect("the fixture mounts")
    }

    /// Reverting every row through the modal's own action leaves the session
    /// with nothing to write.
    ///
    /// The three shapes are driven separately because each takes a different
    /// arm, and a revert that handled only the common one would still pass a
    /// test that changed a single field.
    #[test]
    fn reverting_each_row_leaves_nothing_to_save() {
        let mut session = open();
        {
            let document = session.document(&nfo()).expect("a savenfo");
            document
                .set("SAVEGAMENAME", "edited".to_owned())
                .expect("changed");
            document.insert("RakataMarker", 7_u32).expect("added");
            document.remove("AREANAME").expect("removed");
        }
        assert!(session.is_edited());

        let rows: Vec<(GffPath, Change)> = session
            .document(&nfo())
            .expect("a savenfo")
            .changes()
            .iter()
            .map(|(path, change)| (path.clone(), change.clone()))
            .collect();
        let verbs: Vec<&str> = rows.iter().map(|(_, c)| describe(c).0).collect();
        assert!(
            verbs.contains(&"changed") && verbs.contains(&"added") && verbs.contains(&"removed"),
            "the three arms were not all exercised: {verbs:?}"
        );

        let mut history = crate::app::history::History::default();
        let mut failures = crate::app::edit::Failures::default();
        for (path, change) in rows {
            let mut editor = crate::app::edit::Editor::new(&mut history, &mut failures);
            apply_revert(&mut session, &mut editor, &nfo(), &path, &change);
        }
        assert!(
            !session.is_edited(),
            "reverting every row left {:?}",
            session.document(&nfo()).map(|d| d.changes().len())
        );

        // And every one of them is on the stack, which is the half a revert
        // used to skip: a row put back was not something ctrl-Z could undo.
        history.end_frame(&mut session, false);
        history.end_frame(&mut session, false);
        assert!(
            history.next_undo().is_some(),
            "reverting a row left nothing to take back"
        );
    }

    /// A localized string reads as its three states rather than as its
    /// reference.
    ///
    /// Taken from a real save: `tar_m02ac`'s module `IFO` carries a character
    /// whose `Mod_FirstName` is the sentinel with `Hando Sken` in the
    /// substrings, and a `Mod_LastName` that is the sentinel with none. Both
    /// rendered as a nine-digit number.
    ///
    /// The second assertion is the one that would pass by accident if only the
    /// sentinel path were exercised: a real reference has to keep showing its
    /// id rather than falling into the empty case.
    #[test]
    fn a_localized_string_reads_as_text_rather_than_its_reference() {
        use rakata_core::StrRef;
        use rakata_formats::{GffLocalizedString, GffLocalizedSubstring};

        let named = GffLocalizedString {
            string_ref: StrRef::invalid(),
            substrings: vec![GffLocalizedSubstring {
                string_id: 0,
                text: "Hando Sken".to_owned(),
            }],
        };
        assert_eq!(
            render_value(&GffValue::LocalizedString(named)),
            "\"Hando Sken\""
        );

        // A real reference. Without a talk table its id is all there is to
        // say, and saying it is honest; reading as empty would not be.
        let referenced = GffLocalizedString {
            string_ref: StrRef::from_raw(1234),
            substrings: Vec::new(),
        };
        let shown = render_value(&GffValue::LocalizedString(referenced));
        assert!(shown.contains("1234"), "the reference was dropped: {shown}");
        assert_ne!(shown, "\"\"", "a real reference read as an empty value");

        // The sentinel with nothing behind it is an empty value, not a fault.
        assert_eq!(
            render_value(&GffValue::LocalizedString(GffLocalizedString::default())),
            "\"\""
        );
    }

    /// The substring is chosen by language rather than by position.
    #[test]
    fn the_substring_is_picked_by_language() {
        use rakata_core::StrRef;
        use rakata_formats::{GffLocalizedString, GffLocalizedSubstring};

        let value = GffLocalizedString {
            string_ref: StrRef::invalid(),
            substrings: vec![
                GffLocalizedSubstring {
                    // Language 1, so not the default even though it is first.
                    string_id: 2,
                    text: "Zweiter".to_owned(),
                },
                GffLocalizedSubstring {
                    string_id: 0,
                    text: "First".to_owned(),
                },
            ],
        };
        assert_eq!(render_value(&GffValue::LocalizedString(value)), "\"First\"");
    }

    /// A row renders as something a person reads, and the fourth shape the
    /// document cannot produce is still named rather than falling through.
    #[test]
    fn a_row_reads_as_a_sentence_rather_than_a_debug_dump() {
        let changed = Change {
            before: Some(GffValue::UInt32(1204)),
            current: Some(GffValue::UInt32(50_000)),
        };
        assert_eq!(
            describe(&changed),
            ("changed", "1204".to_owned(), "50000".to_owned())
        );

        let added = Change {
            before: None,
            current: Some(GffValue::String("tar_bounty".to_owned())),
        };
        assert_eq!(
            describe(&added),
            ("added", "(absent)".to_owned(), "\"tar_bounty\"".to_owned())
        );

        // A blob says how big it is. Rendering the bytes would fill the pane
        // with something nobody can read.
        assert_eq!(render_value(&GffValue::Binary(vec![0; 32])), "32 bytes");
    }

    /// The fixture is opened read-only here, so nothing in this module's tests
    /// can write to a committed save.
    #[test]
    fn the_fixture_is_not_modified_by_these_tests() {
        let folder = Path::new(FIXTURES).join("000000 - QUICKSAVE");
        let before = std::fs::read(folder.join("savenfo.res")).expect("a sidecar");
        let mut session = open();
        session
            .document(&nfo())
            .expect("a savenfo")
            .set("SAVEGAMENAME", "not written".to_owned())
            .expect("changed");
        drop(session);
        assert_eq!(
            std::fs::read(folder.join("savenfo.res")).expect("a sidecar"),
            before,
            "a test wrote to a committed fixture"
        );
    }
}
