//! Campaign plot state: the flags and counters scripts read.
//!
//! # This panel edits differently from every other one, and it has to
//!
//! A global's value is a position inside a packed block rather than a field, so
//! no address names one and `document.set` cannot reach it. `rakata_save`'s
//! globals module says why at length. What it means here: this panel edits the
//! typed view and writes the whole block back, and the review pane decodes both
//! sides to say which globals moved.
//!
//! Reading the view out of the document rather than off the mount is what keeps
//! that honest. The mount holds the file as opened; the document holds it as it
//! now stands, and an edit has to be measured against the second.
//!
//! # Grouped by name, case folded
//!
//! A late-game save carries hundreds of booleans, and their names carry the
//! area they belong to as a first segment. Folding case before grouping is not
//! tidiness: the corpus spells one planet `TAR`, `Tar` and `tar`, so grouping on
//! the literal text splits one area across three headings and a user looking for
//! a flag finds two thirds of them.

use std::collections::BTreeMap;

use egui::Ui;

use rakata_formats::GffValue;
use rakata_save::globalvars::{GlobalKind, GlobalValue, GlobalVars};

use crate::app::history::History;
use crate::session::{DocumentId, SaveSession};

/// The file the globals live in.
pub(crate) fn document_id() -> DocumentId {
    DocumentId::Sidecar("GLOBALVARS.res".to_owned())
}

/// The blocks a write-back may touch.
///
/// Named rather than derived from the re-encoded struct, so a field this panel
/// has no business changing cannot ride along on one.
const BLOCKS: [&str; 4] = ["ValBoolean", "ValNumber", "ValLocation", "ValString"];

/// The heading a name belongs under.
///
/// Its first underscore-separated segment, upper cased. The fold is the whole
/// point; see the module docs.
fn heading(name: &str) -> String {
    name.split('_').next().unwrap_or(name).to_ascii_uppercase()
}

/// Draws the panel.
pub(super) fn render(
    ui: &mut Ui,
    session: &mut SaveSession,
    filter: &mut String,
    history: &mut History,
) {
    let Ok(document) = session.document(&document_id()) else {
        ui.label("This save carries no globals sidecar, so it records no plot state.");
        return;
    };
    // Through the view rather than off the root struct. The trait impl checks
    // the container's own magic, so a file that is not a globals table is
    // refused here instead of decoding to an empty set of globals and looking
    // like a save that has none.
    let globals = match document.view::<GlobalVars>() {
        Ok(globals) => globals,
        Err(error) => {
            ui.colored_label(egui::Color32::from_rgb(0xC0, 0x50, 0x30), error.to_string());
            return;
        }
    };

    ui.horizontal(|ui| {
        ui.label("Find");
        ui.text_edit_singleline(filter);
        if !filter.is_empty() && ui.button("clear").clicked() {
            filter.clear();
        }
    });
    ui.separator();

    let needle = filter.to_ascii_lowercase();
    let mut grouped: BTreeMap<String, Vec<(GlobalKind, String)>> = BTreeMap::new();
    for (kind, name) in globals.names() {
        if !needle.is_empty() && !name.to_ascii_lowercase().contains(&needle) {
            continue;
        }
        grouped
            .entry(heading(name))
            .or_default()
            .push((kind, name.to_owned()));
    }

    if grouped.is_empty() {
        ui.label(if filter.is_empty() {
            "This save records no plot state yet."
        } else {
            "No global matches that."
        });
        return;
    }

    let mut edit: Option<(GlobalKind, String, GlobalValue)> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (group, mut names) in grouped {
                names.sort();
                egui::CollapsingHeader::new(format!("{group} ({})", names.len()))
                    .default_open(!needle.is_empty())
                    .show(ui, |ui| {
                        egui::Grid::new(format!("globals-{group}"))
                            .num_columns(2)
                            .striped(true)
                            .show(ui, |ui| {
                                for (kind, name) in &names {
                                    ui.monospace(name);
                                    if let Some(new) = control(ui, &globals, *kind, name) {
                                        edit = Some((*kind, name.clone(), new));
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            }
        });

    if let Some((kind, name, value)) = edit {
        apply(
            history,
            &document_id(),
            document,
            globals,
            kind,
            &name,
            value,
        );
    }
}

/// The control for one global, which differs by what its catalogue holds.
///
/// A location renders and does not edit: a point and a facing are not something
/// this panel has a way to let somebody choose meaningfully, and a pair of
/// number boxes would be an edit nobody could aim.
fn control(ui: &mut Ui, globals: &GlobalVars, kind: GlobalKind, name: &str) -> Option<GlobalValue> {
    match globals.value(kind, name)? {
        GlobalValue::Boolean(mut flag) => ui
            .checkbox(&mut flag, "")
            .changed()
            .then_some(GlobalValue::Boolean(flag)),
        GlobalValue::Number(mut value) => ui
            .add(egui::DragValue::new(&mut value))
            .changed()
            .then_some(GlobalValue::Number(value)),
        GlobalValue::String(mut text) => ui
            .text_edit_singleline(&mut text)
            .changed()
            .then_some(GlobalValue::String(text)),
        GlobalValue::Location(at) => {
            let [x, y, z] = at.position;
            ui.monospace(format!("({x}, {y}, {z})"));
            None
        }
    }
}

/// Writes one changed global back through the document.
///
/// The whole block, because a block is the smallest thing a document can
/// address here.
///
/// Skipping a block that has not changed is an early-out and not what keeps
/// the change map clean: the document drops a recording whose value comes back
/// to what the file held, so setting all four blocks every time would record
/// the same one row. What the check saves is three comparisons of up to a
/// couple of kilobytes on every keystroke, which is worth having and would not
/// be missed if it went.
fn apply(
    history: &mut History,
    id: &DocumentId,
    document: &mut rakata_formats::GffDocument,
    mut globals: GlobalVars,
    kind: GlobalKind,
    name: &str,
    value: GlobalValue,
) {
    if let Err(error) = globals.set(kind, name, value) {
        tracing::error!(%name, %error, "a global edit did not apply");
        return;
    }
    let encoded = globals.to_gff();
    // One action across every block it lands in. A variable sits in whichever
    // of the packed blocks its type uses, and those are separate root fields,
    // so recording them separately would let undo take back half of one edit.
    let blocks: Vec<_> = BLOCKS.iter().map(|label| label_path(label)).collect();
    let _: Result<(), std::convert::Infallible> =
        history.around_all(id, &blocks, document, |document| {
            for label in BLOCKS {
                let Some(after) = encoded.field(label) else {
                    continue;
                };
                if document.get(label).is_ok_and(|before| before == after) {
                    continue;
                }
                if let Err(error) = document.set_at(&label_path(label), after.clone()) {
                    tracing::error!(%label, %error, "a globals block would not be written");
                }
            }
            Ok(())
        });
}

/// One block's address.
fn label_path(label: &str) -> rakata_formats::GffPath {
    use std::str::FromStr as _;
    rakata_formats::GffPath::from_str(label).expect("a block label is a one-segment address")
}

/// The globals a change to one of these blocks actually moved.
///
/// What the review pane shows instead of "a hundred bytes became a hundred
/// different bytes". Derived from the two states rather than recorded, so it
/// cannot disagree with them.
///
/// `None` when the change is not a globals block, which is every other row the
/// pane draws.
pub(super) fn describe_block_change(
    document: &rakata_formats::GffDocument,
    label: &str,
    before: Option<&GffValue>,
) -> Option<Vec<String>> {
    if !BLOCKS.contains(&label) {
        return None;
    }
    // The file as it now stands, and the same file with this one block put
    // back to what it held. Decoding both gives the names on either side
    // without this panel knowing how a block is laid out.
    let now = document.view::<GlobalVars>().ok()?;
    let mut was_root = document.gff().root.clone();
    match before {
        Some(value) => {
            let path = label_path(label);
            // A failure here would leave `was` decoding the current block, so
            // every global in it would read as unchanged and the row would
            // claim a hundred bytes moved and name none of them.
            if let Err(error) = was_root.set(&path, value.clone()) {
                tracing::error!(label, %error, "a globals block would not be put back to describe it");
                return None;
            }
        }
        // The block was absent before, so the earlier reading has no globals of
        // that kind at all, which is what an empty block decodes to.
        None => was_root.fields.retain(|field| field.label != label),
    }
    let was = GlobalVars::from_root(&was_root);

    Some(
        GlobalVars::differences(&was, &now)
            .into_iter()
            .map(|moved| {
                let show = |value: Option<GlobalValue>| {
                    value.map_or_else(|| "(absent)".to_owned(), |value| value.to_string())
                };
                format!(
                    "{}  {} -> {}",
                    moved.name,
                    show(moved.before),
                    show(moved.after)
                )
            })
            .collect(),
    )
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

    /// One planet's flags land under one heading whatever the file spells them.
    ///
    /// The corpus writes the same area as `TAR`, `Tar` and `tar`. Grouping on
    /// the literal text puts a third of an area's flags under each, and
    /// somebody searching for one finds the wrong two thirds.
    #[test]
    fn the_same_area_spelled_three_ways_is_one_heading() {
        assert_eq!(heading("Tar_GortonAl"), "TAR");
        assert_eq!(heading("TAR_bounty01"), "TAR");
        assert_eq!(heading("tar_something"), "TAR");
        // And a name with no separator is its own heading rather than empty.
        assert_eq!(heading("Foo"), "FOO");
    }

    /// An edit through the panel reaches the document, and the review pane
    /// reads it back as the global that moved rather than as a blob.
    ///
    /// This is the join the whole exception rests on. The panel writes a whole
    /// block; the pane decodes both sides. If either half is wrong the user
    /// sees a hundred bytes becoming a hundred bytes, which is the outcome this
    /// design exists to avoid.
    #[test]
    fn an_edit_reads_back_as_the_global_that_moved() {
        let mut session = session("000008 - Game7");
        let document = session.document(&document_id()).expect("a globals sidecar");
        let globals = document.view::<GlobalVars>().expect("a globals table");

        let name = globals
            .booleans
            .iter()
            .find(|global| !global.name.is_empty())
            .map(|global| global.name.clone())
            .expect("the fixture carries booleans");
        let GlobalValue::Boolean(was) = globals
            .value(GlobalKind::Boolean, &name)
            .expect("it was just listed")
        else {
            unreachable!("the boolean catalogue holds booleans")
        };

        apply(
            &mut History::default(),
            &document_id(),
            document,
            globals,
            GlobalKind::Boolean,
            &name,
            GlobalValue::Boolean(!was),
        );

        // Exactly one block moved, and it is the one that holds booleans.
        let changes: Vec<String> = document
            .changes()
            .keys()
            .map(std::string::ToString::to_string)
            .collect();
        assert_eq!(changes, ["ValBoolean"], "a block nobody edited was written");

        let change = document
            .changes()
            .values()
            .next()
            .expect("one change")
            .clone();
        let rows = describe_block_change(document, "ValBoolean", change.before.as_ref())
            .expect("a globals block decodes");
        assert_eq!(
            rows,
            [format!("{name}  {was} -> {}", !was)],
            "the pane would have shown a blob"
        );
    }

    /// Setting a global back to what the file held leaves nothing to save.
    ///
    /// The block is re-encoded either way, so this only holds if the encoder is
    /// deterministic. It is the property that makes the change map trustworthy
    /// for this file, and nothing else here would catch it breaking.
    #[test]
    fn setting_a_global_back_leaves_no_change() {
        let mut session = session("000008 - Game7");
        let document = session.document(&document_id()).expect("a globals sidecar");
        let start = document.view::<GlobalVars>().expect("a globals table");
        let name = start.booleans[0].name.clone();
        let GlobalValue::Boolean(was) = start.value(GlobalKind::Boolean, &name).expect("listed")
        else {
            unreachable!()
        };

        apply(
            &mut History::default(),
            &document_id(),
            document,
            start,
            GlobalKind::Boolean,
            &name,
            GlobalValue::Boolean(!was),
        );
        assert_eq!(document.changes().len(), 1);

        let now = document.view::<GlobalVars>().expect("a globals table");
        apply(
            &mut History::default(),
            &document_id(),
            document,
            now,
            GlobalKind::Boolean,
            &name,
            GlobalValue::Boolean(was),
        );
        assert!(
            document.changes().is_empty(),
            "a round trip left {:?}",
            document.changes().keys().collect::<Vec<_>>()
        );
    }

    /// A file that is not a globals table is refused rather than decoded to an
    /// empty set of globals.
    ///
    /// Reading off the root struct cannot tell: a root says nothing about
    /// which file it came from, so a party table would come back with no
    /// globals at all and read as a save that has none.
    #[test]
    fn another_sidecar_is_refused_rather_than_read_as_empty() {
        let mut session = session("000008 - Game7");
        let party = DocumentId::Sidecar("PARTYTABLE.res".to_owned());
        let document = session.document(&party).expect("a party table");

        assert!(
            document.view::<GlobalVars>().is_err(),
            "a party table decoded as a globals table"
        );
        // And off the root it does exactly what the check exists to prevent.
        let unchecked = GlobalVars::from_root(&document.gff().root);
        assert!(
            unchecked.booleans.is_empty() && unchecked.numbers.is_empty(),
            "the unchecked read found globals in a party table, so this test proves nothing"
        );
    }
}
