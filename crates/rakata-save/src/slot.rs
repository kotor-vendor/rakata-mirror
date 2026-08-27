//! Save discovery: the folder and its sidecars, never the archive.
//!
//! A save is a folder. Everything expensive lives in `SAVEGAME.sav`, which
//! grows with every module visited and runs to megabytes late in a
//! playthrough; everything a save-list needs lives in the few hundred bytes of
//! `savenfo.res` beside it.
//!
//! [`SaveSlot`] is the cheap half and **never opens the archive**. That is not
//! an optimisation, it is what the engine's own load menu does, and it is why
//! a slot whose archive is destroyed still lists with its name, area and play
//! time intact. Mounting is a separate stage for the same reason.
//!
//! ## Failure is per slot
//!
//! [`SaveSlot::read`] cannot fail. A folder that will not give up its metadata
//! comes back carrying [`SlotDefect`]s instead, because a save list showing
//! nothing because one save is damaged is the worst available behaviour. The
//! only error [`SaveSlot::discover`] returns is failing to read the saves
//! directory itself, which is not about any one slot.

use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};
use std::{fs, io};

use rakata_core::fs::find_case_insensitive_file;
use rakata_formats::{read_gff_from_bytes, GffStruct};

use rakata_formats::schema::FromGff;

use crate::nfo::Nfo;

/// Top-level labels only the manual and quicksave writer emits.
const STANDARD_MARKERS: [&str; 8] = [
    "SAVEGAMENAME",
    "LIVECONTENT",
    "LIVE1",
    "LIVE2",
    "LIVE3",
    "LIVE4",
    "LIVE5",
    "LIVE6",
];

/// Top-level labels only the autosave writer emits.
///
/// `STARTWAYPOINT` and the ten `TIME_*` fields belong to this write path too,
/// but they sit *inside* `AUTOSAVEPARAMS` rather than at the top level, so
/// `AUTOSAVEPARAMS` already stands for them and descending would add nothing.
const AUTOSAVE_MARKERS: [&str; 3] = ["PCAUTOSAVE", "AUTOSAVEPARAMS", "SCREENSHOT"];

/// Which of the engine's slots a folder is, read from its name.
///
/// Slots `0` and `1` are reserved as hardcoded literals rather than derived by
/// scanning, and manual saves start at `2`. The words `QUICKSAVE` and
/// `AUTOSAVE` are the name half of the ordinary `NNNNNN - <name>` format
/// rather than directory names in their own right, so the number is what
/// classifies a slot and the suffix is decoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotRole {
    /// Slot `0`, written by the quicksave path.
    QuickSave,
    /// Slot `1`, written by the autosave path.
    AutoSave,
    /// Slot `2` and up, written by the manual save flow.
    Manual,
    /// The folder name does not carry a slot number, so nothing the engine
    /// writes produced it. A save manager or an unpacked archive, most likely.
    Foreign,
}

/// Which write path produced a slot's `savenfo.res`.
///
/// Decided by the sidecar's own field set rather than by whether `pifo.ifo`
/// sits beside it. The two agreed in every folder measured, so the corpus
/// cannot say which is authoritative and this is a design call: the field set
/// is what the engine's writer emitted and its loader reads, while a file
/// beside it can be added or stripped by anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaveContentKind {
    /// Manual save or quicksave. Both come from one writer and emit one field
    /// set, so nothing inside the file separates them; [`SlotRole`] does.
    Standard,
    /// Autosave.
    Autosave,
    /// The field set answers neither way.
    ///
    /// Reachable two ways, from truncation or a foreign writer: a sidecar
    /// carrying no discriminator from either set, or one carrying both.
    /// Folding either into [`Self::Standard`] would assert something nobody
    /// measured.
    Indeterminate,
}

/// Something wrong with one slot that did not stop it being listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotDefect {
    /// The folder holds no `savenfo.res`, so it has no metadata to show.
    NfoMissing,
    /// `savenfo.res` is there and could not be read or parsed.
    NfoUnreadable {
        /// What went wrong, as the reader reported it.
        detail: String,
    },
    /// `savenfo.res` parsed as a GFF of some other type.
    NfoWrongType {
        /// The file type the sidecar actually carries.
        found: [u8; 4],
    },
    /// The sidecar's field set and `pifo.ifo`'s presence disagree, which means
    /// something rearranged the folder.
    ///
    /// Both come from the same writer, so they cannot legitimately come apart.
    /// `DoPCAutosave` writes `PCAUTOSAVE` into the sidecar and copies
    /// `pifo.ifo` in beside the archive; the manual path does neither. The
    /// scratch file the copy comes from is written on every module exit
    /// whatever kind of save follows, so a manual save has none for the plain
    /// reason that its writer never performs the copy.
    ///
    /// **Never seen in any save measured**, which is what should be expected
    /// of a folder nothing has touched rather than a gap in the corpus. The
    /// kind is not in doubt when this fires: the sidecar decides it and this
    /// says the folder around it does not match.
    ContentKindDisagreement {
        /// Whether `pifo.ifo` is present, which the autosave path writes.
        pifo_present: bool,
    },
}

impl Display for SlotDefect {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NfoMissing => write!(formatter, "the folder holds no savenfo.res"),
            Self::NfoUnreadable { detail } => {
                write!(formatter, "savenfo.res could not be read: {detail}")
            }
            Self::NfoWrongType { found } => write!(
                formatter,
                "savenfo.res is a '{}' file rather than 'NFO '",
                String::from_utf8_lossy(found).trim_end()
            ),
            Self::ContentKindDisagreement { pifo_present } => write!(
                formatter,
                "savenfo's field set disagrees with pifo.ifo being {}",
                if *pifo_present { "present" } else { "absent" }
            ),
        }
    }
}

/// One save folder, read without opening its archive.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveSlot {
    /// The folder itself, which is where mounting starts.
    pub path: PathBuf,
    /// The slot number off the folder name, absent when it carries none.
    pub slot_number: Option<u32>,
    /// The name half of the folder name, empty when there is none.
    ///
    /// Engine-written at save time and mutable by anything afterwards, which
    /// is why it is kept beside the sidecar's own name rather than merged into
    /// it. `savenfo.md` has the two as independent lines in the load menu.
    pub folder_suffix: String,
    /// Which of the engine's slots this is.
    pub role: SlotRole,
    /// Which write path produced the sidecar.
    pub content: SaveContentKind,
    /// The load-menu entry the sidecar holds, absent when it could not be read.
    ///
    /// The engine's menu has no display layer between the file and the row:
    /// `LoadData` reads each label into the entry's own member and the row
    /// shows what the member holds. So the entry is exactly what [`Nfo`]
    /// models, and reading the labels beside the view instead would disagree
    /// with the engine on `SAVEGAMENAME`, where an absent label reads back as
    /// `"Old Save Game"` and a present-but-empty one reads back empty.
    pub nfo: Option<Nfo>,
    /// Whether the engine left a `CORRUPT.res` marker in the folder.
    ///
    /// Written when an unpack failed partway, and cleared only incidentally by
    /// a later successful save to the same slot. The engine's own menu stops
    /// reading `savenfo.res` when it sees this and blanks the preview; this
    /// reads the sidecar anyway and reports the marker, because showing a user
    /// what is still legible about a damaged save is the point of listing it.
    pub corrupt_marker: bool,
    /// What went wrong while reading this slot, if anything.
    pub defects: Vec<SlotDefect>,
}

impl SaveSlot {
    /// Lists every save folder under `dir`, cheapest first pass.
    ///
    /// A child directory counts as a slot when its name carries a slot number
    /// or it holds a `savenfo.res`, so a folder renamed by a save manager
    /// still lists while an unrelated directory does not. Results are ordered
    /// by slot number, then by folder name, so a list UI gets a stable order
    /// without sorting again.
    ///
    /// # Errors
    ///
    /// Only when `dir` itself cannot be read. A folder inside it that cannot
    /// be read is a slot carrying [`SlotDefect`]s, not a failed walk.
    pub fn discover(dir: impl AsRef<Path>) -> Result<Vec<Self>, io::Error> {
        let mut slots = Vec::new();
        for entry in fs::read_dir(dir.as_ref())? {
            let path = entry?.path();
            if !path.is_dir() {
                continue;
            }
            let slot = Self::read(&path);
            // An unrelated directory is not a damaged save, and listing it as
            // one would put noise in front of every caller.
            if slot.slot_number.is_some() || !slot.defects.contains(&SlotDefect::NfoMissing) {
                slots.push(slot);
            }
        }
        slots.sort_by(|a, b| {
            a.slot_number
                .cmp(&b.slot_number)
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(slots)
    }

    /// Reads one save folder.
    ///
    /// Cannot fail: a folder that will not give up its metadata comes back
    /// with what the folder name alone says and the rest recorded in
    /// [`Self::defects`].
    pub fn read(folder: impl AsRef<Path>) -> Self {
        let folder = folder.as_ref();
        let (slot_number, folder_suffix) = parse_folder_name(folder);
        let mut defects = Vec::new();

        // One parse answers both halves. Values come off the view, which is
        // what the engine loads; marker presence comes off the tree, which a
        // projection cannot express because an absent label and a substituted
        // one arrive in the same member.
        let root = read_nfo(folder, &mut defects);
        let content = content_kind(root.as_ref());

        // The two signals agreed everywhere they were measured, so a
        // disagreement is a thing no real save produces rather than a case
        // with an established resolution.
        let pifo_present = exists_case_insensitively(folder, "pifo.ifo");
        let expected_pifo = match content {
            SaveContentKind::Autosave => Some(true),
            SaveContentKind::Standard => Some(false),
            SaveContentKind::Indeterminate => None,
        };
        if expected_pifo.is_some_and(|expected| expected != pifo_present) {
            defects.push(SlotDefect::ContentKindDisagreement { pifo_present });
        }

        Self {
            path: folder.to_path_buf(),
            slot_number,
            role: match slot_number {
                Some(0) => SlotRole::QuickSave,
                Some(1) => SlotRole::AutoSave,
                Some(_) => SlotRole::Manual,
                None => SlotRole::Foreign,
            },
            folder_suffix,
            content,
            nfo: root.as_ref().map(Nfo::from_root),
            corrupt_marker: exists_case_insensitively(folder, "CORRUPT.res"),
            defects,
        }
    }

    /// The name line to show for this slot.
    ///
    /// Whatever the sidecar's entry holds, which is what the engine's menu
    /// shows: `"Old Save Game"` where the label is absent, and empty where it
    /// is there and empty. A save nobody typed a name for is the ordinary
    /// case, so an empty line here is not a gap to fill.
    ///
    /// The folder suffix stands in only where there is no entry at all. That
    /// is a different situation rather than a fallback for an empty name: the
    /// suffix is engine-written at save time and mutable by anything after, so
    /// it is the last thing left when the sidecar is gone.
    pub fn display_name(&self) -> &str {
        match &self.nfo {
            Some(nfo) => &nfo.save_name,
            None => &self.folder_suffix,
        }
    }

    /// Whether anything went wrong reading this slot.
    pub fn is_intact(&self) -> bool {
        self.defects.is_empty() && !self.corrupt_marker
    }
}

/// Splits `NNNNNN - <name>` into its number and its suffix.
///
/// The engine writes exactly six digits; fewer are accepted so a folder a tool
/// renamed still classifies. A name that is not digits-space-hyphen-space-text
/// yields no number, which is what makes the slot [`SlotRole::Foreign`].
fn parse_folder_name(folder: &Path) -> (Option<u32>, String) {
    let Some(name) = folder.file_name().and_then(|name| name.to_str()) else {
        return (None, String::new());
    };
    let Some((digits, suffix)) = name.split_once(" - ") else {
        return (None, name.to_string());
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return (None, name.to_string());
    }
    match digits.parse::<u32>() {
        Ok(number) => (Some(number), suffix.to_string()),
        // Digits too wide for the slot space describe no slot the engine has.
        Err(_) => (None, name.to_string()),
    }
}

/// Reads and parses `savenfo.res`, recording why it could not be.
fn read_nfo(folder: &Path, defects: &mut Vec<SlotDefect>) -> Option<GffStruct> {
    let Some(path) = find_case_insensitive_file(folder, "savenfo.res")
        .ok()
        .flatten()
    else {
        defects.push(SlotDefect::NfoMissing);
        return None;
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(source) => {
            defects.push(SlotDefect::NfoUnreadable {
                detail: source.to_string(),
            });
            return None;
        }
    };
    let gff = match read_gff_from_bytes(&bytes) {
        Ok(gff) => gff,
        Err(source) => {
            defects.push(SlotDefect::NfoUnreadable {
                detail: source.to_string(),
            });
            return None;
        }
    };
    if gff.file_type != <Nfo as FromGff>::MAGIC {
        defects.push(SlotDefect::NfoWrongType {
            found: gff.file_type,
        });
        return None;
    }
    Some(gff.root)
}

/// Decides the write path from the sidecar's top-level labels.
fn content_kind(root: Option<&GffStruct>) -> SaveContentKind {
    let Some(root) = root else {
        return SaveContentKind::Indeterminate;
    };
    let standard = STANDARD_MARKERS
        .iter()
        .any(|label| root.field(label).is_some());
    let autosave = AUTOSAVE_MARKERS
        .iter()
        .any(|label| root.field(label).is_some());
    match (standard, autosave) {
        (true, false) => SaveContentKind::Standard,
        (false, true) => SaveContentKind::Autosave,
        // Neither is a truncated or foreign sidecar; both is a file no engine
        // write path produces. Answering either way would be a guess.
        (false, false) | (true, true) => SaveContentKind::Indeterminate,
    }
}

/// Whether `name` exists in `folder`, matched the way the engine reads it.
fn exists_case_insensitively(folder: &Path, name: &str) -> bool {
    find_case_insensitive_file(folder, name)
        .ok()
        .flatten()
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rakata_formats::gff_label;
    use rakata_formats::schema::HasSchema;

    use rakata_formats::{write_gff_to_vec, Gff, GffValue};
    use tempfile::TempDir;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/saves");

    fn fixture(name: &str) -> PathBuf {
        Path::new(FIXTURES).join(name)
    }

    /// Copies a fixture save folder into a temp dir so a test can damage it.
    fn copy_fixture(into: &Path, name: &str) -> PathBuf {
        let target = into.join(name);
        fs::create_dir_all(&target).expect("create slot dir");
        for entry in fs::read_dir(fixture(name)).expect("read fixture") {
            let source = entry.expect("entry").path();
            if source.is_file() {
                let file = source.file_name().expect("file name");
                fs::copy(&source, target.join(file)).expect("copy");
            }
        }
        target
    }

    /// The sidecar's raw tree, for asserting a label's presence rather than
    /// its value. The view cannot answer that, which is the reason both halves
    /// exist.
    fn nfo_root(folder: PathBuf) -> GffStruct {
        let bytes = fs::read(folder.join("savenfo.res")).expect("read sidecar");
        read_gff_from_bytes(&bytes).expect("parse sidecar").root
    }

    fn slot_named<'a>(slots: &'a [SaveSlot], suffix: &str) -> &'a SaveSlot {
        slots
            .iter()
            .find(|slot| slot.folder_suffix == suffix)
            .unwrap_or_else(|| panic!("no slot with suffix {suffix}"))
    }

    // -- Roles and content kinds off the fixtures --

    #[test]
    fn the_committed_saves_classify_by_slot_number_and_field_set() {
        let slots = SaveSlot::discover(FIXTURES).expect("fixtures list");

        // Ordered by slot number, so the reserved two lead.
        let ordered: Vec<(Option<u32>, SlotRole, SaveContentKind)> = slots
            .iter()
            .map(|slot| (slot.slot_number, slot.role, slot.content))
            .collect();
        assert_eq!(
            ordered,
            vec![
                (Some(0), SlotRole::QuickSave, SaveContentKind::Standard),
                (Some(1), SlotRole::AutoSave, SaveContentKind::Autosave),
                (Some(7), SlotRole::Manual, SaveContentKind::Standard),
                (Some(8), SlotRole::Manual, SaveContentKind::Standard),
            ]
        );
        assert!(slots.iter().all(SaveSlot::is_intact), "{slots:?}");
    }

    #[test]
    fn a_slot_carries_the_metadata_a_save_list_shows() {
        let slot = SaveSlot::read(fixture("000007 - Game6"));
        let nfo = slot.nfo.as_ref().expect("the fixture has a sidecar");

        assert_eq!(nfo.area_name, "Taris - Hideout");
        assert_eq!(nfo.time_played, 3111);
        assert!(!nfo.last_module.is_empty());
        assert_eq!(slot.path, fixture("000007 - Game6"));
    }

    // -- Display name, both directions --

    #[test]
    fn a_typed_name_is_shown_as_typed() {
        // The quicksave's name and its folder suffix are the same string, so
        // it cannot show which source won on its own. Rewrite the sidecar of a
        // fixture whose suffix differs, or this passes against an
        // implementation that never reads the field.
        assert_eq!(
            SaveSlot::read(fixture("000000 - QUICKSAVE")).display_name(),
            "QUICKSAVE"
        );

        let temp = TempDir::new().expect("tempdir");
        let folder = copy_fixture(temp.path(), "000007 - Game6");
        let mut root = GffStruct::new(-1);
        root.push_field(
            gff_label!("SAVEGAMENAME"),
            GffValue::String("Before Malak".into()),
        );
        root.push_field(gff_label!("LIVECONTENT"), GffValue::UInt8(0));
        fs::write(
            folder.join("savenfo.res"),
            write_gff_to_vec(&Gff::new(<Nfo as FromGff>::MAGIC, root)).expect("encode"),
        )
        .expect("write sidecar");
        assert_eq!(SaveSlot::read(&folder).display_name(), "Before Malak");
    }

    /// The two states `savenfo.md` separates, off two real saves rather than
    /// one built to order. `LoadData` checks the read's own found-flag and
    /// assigns the literal into the entry's name member for a genuinely absent
    /// label, so the two are different answers rather than one answer and a
    /// blank.
    #[test]
    fn an_absent_savegamename_and_an_empty_one_read_back_differently() {
        let absent = SaveSlot::read(fixture("000001 - AUTOSAVE"));
        assert!(
            !nfo_root(fixture("000001 - AUTOSAVE"))
                .fields
                .iter()
                .any(|field| field.label == "SAVEGAMENAME"),
            "this fixture is the one that omits the label; if it grew one, \
             the assertion below stops testing absence"
        );
        assert_eq!(absent.display_name(), "Old Save Game");

        let empty = SaveSlot::read(fixture("000007 - Game6"));
        assert_eq!(
            nfo_root(fixture("000007 - Game6")).field("SAVEGAMENAME"),
            Some(&GffValue::String(String::new())),
            "this fixture is the one that carries the label empty"
        );
        assert_eq!(
            empty.display_name(),
            "",
            "a save nobody named lists blank; the folder suffix is a different \
             line, not a repair for this one"
        );
    }

    /// The marker sets and the view have to describe the same file. A marker
    /// that is not a label `Nfo` declares is a typo or a rename, and content
    /// classification would silently stop firing for it.
    #[test]
    fn every_content_marker_is_a_label_the_view_declares() {
        let declared: Vec<&str> = Nfo::schema()
            .iter()
            .map(|field| field.label.as_str())
            .collect();
        for marker in STANDARD_MARKERS.iter().chain(AUTOSAVE_MARKERS.iter()) {
            assert!(
                declared.contains(marker),
                "`{marker}` is a content marker and not a label Nfo declares; \
                 declared: {declared:?}"
            );
        }
    }

    // -- The property the two-stage split exists for --

    #[test]
    fn a_slot_whose_archive_is_gone_still_discovers_intact() {
        let temp = TempDir::new().expect("tempdir");
        let destroyed = copy_fixture(temp.path(), "000007 - Game6");
        fs::remove_file(destroyed.join("SAVEGAME.sav")).expect("remove archive");
        let truncated = copy_fixture(temp.path(), "000008 - Game7");
        fs::write(truncated.join("SAVEGAME.sav"), b"not an archive").expect("truncate");

        let slots = SaveSlot::discover(temp.path()).expect("list");
        assert_eq!(slots.len(), 2);
        for slot in &slots {
            assert!(
                slot.is_intact(),
                "the archive is not read, so its state cannot make a slot defective: {slot:?}"
            );
            let nfo = slot.nfo.as_ref().unwrap_or_else(|| panic!("{slot:?}"));
            assert!(!nfo.area_name.is_empty(), "{slot:?}");
            assert_ne!(nfo.time_played, 0, "{slot:?}");
        }
        assert_eq!(slot_named(&slots, "Game6").folder_suffix, "Game6");
    }

    // -- Damage --

    #[test]
    fn one_damaged_folder_does_not_cost_the_walk() {
        let temp = TempDir::new().expect("tempdir");
        copy_fixture(temp.path(), "000007 - Game6");
        let broken = copy_fixture(temp.path(), "000008 - Game7");
        fs::write(broken.join("savenfo.res"), b"not a gff").expect("corrupt the sidecar");
        let empty = temp.path().join("000009 - Game8");
        fs::create_dir_all(&empty).expect("create empty slot");

        let slots = SaveSlot::discover(temp.path()).expect("list");
        assert_eq!(slots.len(), 3, "{slots:?}");

        let healthy = slot_named(&slots, "Game6");
        assert!(healthy.is_intact());
        assert_eq!(
            healthy.nfo.as_ref().expect("sidecar").area_name,
            "Taris - Hideout"
        );

        let unreadable = slot_named(&slots, "Game7");
        assert!(matches!(
            unreadable.defects.as_slice(),
            [SlotDefect::NfoUnreadable { .. }]
        ));
        // The folder name still classifies it, which is the whole point of
        // reading that first.
        assert_eq!(unreadable.role, SlotRole::Manual);
        assert_eq!(unreadable.display_name(), "Game7");

        let bare = slot_named(&slots, "Game8");
        assert_eq!(bare.defects, vec![SlotDefect::NfoMissing]);
        assert_eq!(bare.slot_number, Some(9));
    }

    #[test]
    fn a_directory_that_is_not_a_save_is_not_listed_as_a_damaged_one() {
        let temp = TempDir::new().expect("tempdir");
        copy_fixture(temp.path(), "000007 - Game6");
        fs::create_dir_all(temp.path().join("screenshots")).expect("unrelated dir");
        fs::write(temp.path().join("notes.txt"), b"loose file").expect("loose file");

        let slots = SaveSlot::discover(temp.path()).expect("list");
        assert_eq!(slots.len(), 1, "{slots:?}");
        assert_eq!(slots[0].folder_suffix, "Game6");
    }

    #[test]
    fn a_folder_a_tool_renamed_still_lists_by_its_sidecar() {
        let temp = TempDir::new().expect("tempdir");
        let renamed = temp.path().join("my backup of Game6");
        fs::create_dir_all(&renamed).expect("create");
        fs::copy(
            fixture("000007 - Game6").join("savenfo.res"),
            renamed.join("savenfo.res"),
        )
        .expect("copy sidecar");

        let slots = SaveSlot::discover(temp.path()).expect("list");
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].role, SlotRole::Foreign);
        assert_eq!(slots[0].slot_number, None);
        assert_eq!(slots[0].content, SaveContentKind::Standard);
        // The sidecar it was given carries an empty name, and that wins over
        // the folder somebody typed. Renaming a folder does not name a save.
        assert_eq!(slots[0].display_name(), "");
        assert_eq!(slots[0].folder_suffix, "my backup of Game6");
    }

    // -- The third content state, which no fixture carries --

    /// Writes a `savenfo.res` holding only the labels both writers share, so
    /// it carries no discriminator either way.
    fn write_shared_only_nfo(folder: &Path) {
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("AREANAME"), GffValue::String("Nowhere".into()));
        root.push_field(
            gff_label!("LASTMODULE"),
            GffValue::String("end_m01aa".into()),
        );
        root.push_field(gff_label!("TIMEPLAYED"), GffValue::UInt32(42));
        let gff = Gff::new(<Nfo as FromGff>::MAGIC, root);
        fs::write(
            folder.join("savenfo.res"),
            write_gff_to_vec(&gff).expect("encode"),
        )
        .expect("write sidecar");
    }

    #[test]
    fn a_sidecar_with_no_discriminator_answers_neither_kind() {
        // Reachable from truncation or a foreign writer. Forcing it into
        // Standard would assert something nobody measured.
        let temp = TempDir::new().expect("tempdir");
        let folder = temp.path().join("000004 - Game3");
        fs::create_dir_all(&folder).expect("create");
        write_shared_only_nfo(&folder);

        let slot = SaveSlot::read(&folder);
        assert_eq!(slot.content, SaveContentKind::Indeterminate);
        // Still a usable listing: the shared fields are all there.
        let nfo = slot.nfo.as_ref().expect("sidecar");
        assert_eq!(nfo.area_name, "Nowhere");
        assert_eq!(nfo.time_played, 42);
        assert_eq!(slot.role, SlotRole::Manual);
        assert!(
            slot.defects.is_empty(),
            "an indeterminate kind sets no expectation about pifo.ifo: {:?}",
            slot.defects
        );
    }

    #[test]
    fn a_sidecar_carrying_both_marker_sets_answers_neither_too() {
        let temp = TempDir::new().expect("tempdir");
        let folder = temp.path().join("000004 - Game3");
        fs::create_dir_all(&folder).expect("create");
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("SAVEGAMENAME"), GffValue::String("mixed".into()));
        root.push_field(gff_label!("PCAUTOSAVE"), GffValue::UInt8(1));
        let gff = Gff::new(<Nfo as FromGff>::MAGIC, root);
        fs::write(
            folder.join("savenfo.res"),
            write_gff_to_vec(&gff).expect("encode"),
        )
        .expect("write");

        assert_eq!(
            SaveSlot::read(&folder).content,
            SaveContentKind::Indeterminate
        );
    }

    #[test]
    fn a_sidecar_of_the_wrong_type_is_reported_rather_than_read() {
        let temp = TempDir::new().expect("tempdir");
        let folder = temp.path().join("000004 - Game3");
        fs::create_dir_all(&folder).expect("create");
        let mut root = GffStruct::new(-1);
        root.push_field(gff_label!("AREANAME"), GffValue::String("Nowhere".into()));
        let gff = Gff::new(*b"UTC ", root);
        fs::write(
            folder.join("savenfo.res"),
            write_gff_to_vec(&gff).expect("encode"),
        )
        .expect("write");

        let slot = SaveSlot::read(&folder);
        assert_eq!(
            slot.defects,
            vec![SlotDefect::NfoWrongType { found: *b"UTC " }]
        );
        assert!(slot.nfo.is_none(), "nothing is read out of it");
    }

    // -- The disagreement no corpus produces --

    #[test]
    fn a_standard_sidecar_beside_a_pifo_reports_the_conflict() {
        let temp = TempDir::new().expect("tempdir");
        let folder = copy_fixture(temp.path(), "000007 - Game6");
        fs::write(folder.join("pifo.ifo"), b"stand-in").expect("plant a pifo");

        let slot = SaveSlot::read(&folder);
        assert_eq!(
            slot.content,
            SaveContentKind::Standard,
            "the field set decides, so the planted file does not move the kind"
        );
        assert_eq!(
            slot.defects,
            vec![SlotDefect::ContentKindDisagreement { pifo_present: true }]
        );
    }

    #[test]
    fn an_autosave_missing_its_pifo_reports_the_conflict_too() {
        let temp = TempDir::new().expect("tempdir");
        let folder = copy_fixture(temp.path(), "000001 - AUTOSAVE");
        fs::remove_file(folder.join("pifo.ifo")).expect("remove pifo");

        let slot = SaveSlot::read(&folder);
        assert_eq!(slot.content, SaveContentKind::Autosave);
        assert_eq!(
            slot.defects,
            vec![SlotDefect::ContentKindDisagreement {
                pifo_present: false
            }]
        );
    }

    // -- The corrupt marker --

    #[test]
    fn the_corrupt_marker_is_reported_and_the_sidecar_still_read() {
        // The engine's menu stops reading savenfo when it sees the marker and
        // blanks the preview. A tool showing a user what is still legible is
        // the opposite call, so this asserts the divergence deliberately.
        let temp = TempDir::new().expect("tempdir");
        let folder = copy_fixture(temp.path(), "000007 - Game6");
        fs::write(folder.join("CORRUPT.res"), b"CORRUPT").expect("plant the marker");

        let slot = SaveSlot::read(&folder);
        assert!(slot.corrupt_marker);
        assert!(!slot.is_intact());
        assert_eq!(
            slot.nfo.as_ref().expect("sidecar").area_name,
            "Taris - Hideout"
        );
        assert!(slot.defects.is_empty(), "the marker is not a read failure");
    }

    // -- Folder-name parsing --

    #[test]
    fn folder_names_split_into_a_number_and_a_suffix() {
        let temp = TempDir::new().expect("tempdir");
        for (name, expected_number, expected_suffix) in [
            ("000231 - Game230", Some(231), "Game230"),
            ("000000 - QUICKSAVE", Some(0), "QUICKSAVE"),
            // Fewer digits than the engine writes, which a renaming tool can
            // produce and which still describes a slot.
            ("7 - Game6", Some(7), "Game6"),
            ("Game6", None, "Game6"),
            ("00x231 - Game230", None, "00x231 - Game230"),
            ("000231-Game230", None, "000231-Game230"),
            // Wider than the slot space, so it names no slot the engine has.
            ("99999999999 - Game", None, "99999999999 - Game"),
        ] {
            let (number, suffix) = parse_folder_name(&temp.path().join(name));
            assert_eq!(number, expected_number, "number of {name:?}");
            assert_eq!(suffix, expected_suffix, "suffix of {name:?}");
        }
    }

    #[test]
    fn a_missing_saves_directory_is_an_error_rather_than_an_empty_list() {
        // Distinguishable from a directory that exists and holds no saves,
        // which is the other thing an empty Vec would have to mean.
        let temp = TempDir::new().expect("tempdir");
        assert!(SaveSlot::discover(temp.path().join("nope")).is_err());
        assert!(SaveSlot::discover(temp.path())
            .expect("an empty dir lists")
            .is_empty());
    }
}
