//! A copy of a save, taken before anything is written to it.
//!
//! # Why a zip rather than a folder
//!
//! The engine's load menu finds saves by looking for folders carrying
//! `savenfo.res`, so a directory copy placed next to a slot shows up in the
//! player's load list as a save the player did not take. A zip is inert to
//! that scan, and it is one file to hand to somebody rather than a folder to
//! remember to compress.
//!
//! # The file set is the save's own
//!
//! [`MountedSave::files`](rakata_save::MountedSave::files) already classifies
//! every entry, and the policy falls out of that classification rather than
//! being decided here. Everything the save consists of goes in, including the
//! files this layer does not recognise and the marker that says the save is
//! damaged: a copy without `CORRUPT.res` presents a damaged save as an intact
//! one, and a copy missing whatever a save manager left behind is not a copy.
//!
//! The one exclusion is a [`Leftover`](SaveFileKind::Leftover), a temp from a
//! commit that failed part way. It is inert and it is not part of the save.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use rakata_save::{SaveFile, SaveFileKind};

/// How many backups a slot keeps when nobody has chosen.
///
/// Chosen rather than derived. It has to be enough history to walk back a bad
/// run of edits, and bounded enough that a slot's backups do not outgrow the
/// save they protect: ten of a late-game save is about the size of the
/// installation's own save folder.
pub const DEFAULT_KEEP_PER_SLOT: usize = 10;

/// The deflate level a backup is written at.
///
/// Measured across the committed autosave fixture and the largest save in the
/// local corpus: level 6 reaches about a fifth of the original in a second or
/// two, and level 9 buys three tenths of a percentage point for two and a half
/// times the wall clock. A backup is written on every save and read almost
/// never, so the seconds are the side that matters.
const COMPRESSION: i64 = 6;

/// What went wrong taking a copy.
///
/// Every variant means nothing was written to the save, because a backup is
/// taken before anything else and a failure here aborts the save.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// A file the save consists of would not read.
    #[error("`{}` could not be read: {source}", .path.display())]
    Unreadable {
        /// The file that would not read.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The archive itself would not be written.
    #[error("the backup `{}` could not be written: {source}", .path.display())]
    Unwritable {
        /// Where the backup was going.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// Something is already at the name this backup would take.
    ///
    /// Refused rather than overwritten. The name carries milliseconds so this
    /// is implausible, and the cost of being wrong is somebody's only good
    /// copy.
    #[error("`{}` already exists", .path.display())]
    NameTaken {
        /// The name that was already taken.
        path: PathBuf,
    },
    /// The zip writer rejected the archive.
    #[error("the backup could not be assembled: {0}")]
    Archive(#[from] zip::result::ZipError),
}

/// A copy that was taken.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Backup {
    /// Where it went.
    pub path: PathBuf,
    /// How big it is on disk.
    pub bytes: u64,
    /// Backups deleted by the retention limit after this one was written.
    pub pruned: Vec<PathBuf>,
}

impl Backup {
    /// The copy that was not taken, because there was nothing to protect.
    ///
    /// An empty path rather than an `Option` around every caller: a save that
    /// wrote nothing took no copy, and both halves of that are the same fact.
    pub fn none() -> Self {
        Self::default()
    }
}

/// Whether a file the save consists of belongs in a copy of it.
fn belongs(file: &SaveFile) -> bool {
    match file.kind {
        SaveFileKind::Archive
        | SaveFileKind::Sidecar
        | SaveFileKind::Marker
        | SaveFileKind::Unrecognised => true,
        // A failed commit's temp. Inert, and not part of the save.
        SaveFileKind::Leftover => false,
    }
}

/// Where a backup of the slot at `folder` taken at `stamp` goes.
///
/// Beside the slot rather than inside it, so the save folder still holds only
/// what the engine put there.
///
/// `stamp` is UTC to the millisecond. Seconds alone collide, because a small
/// slot compresses well inside one and two quick saves would then produce one
/// name. Local time would repeat an hour of names every autumn and, worse, sort
/// a later backup ahead of an earlier one, which matters because retention
/// reads this name rather than the file's metadata.
fn destination(folder: &Path, stamp: &str) -> PathBuf {
    let slot = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "save".to_owned());
    let parent = folder.parent().unwrap_or(folder);
    parent.join(format!("{slot}.{stamp}.zip"))
}

/// The stamp a backup taken now is named with.
fn stamp_now() -> String {
    chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ").to_string()
}

/// Copies the save at `folder` into a zip beside it, then prunes old copies.
///
/// `files` is the save's own disclosed set, so a caller cannot accidentally
/// back up less than the save consists of.
///
/// Pruning runs only once the copy is written, so a failed backup never costs
/// an old one. The most recent is never pruned whatever the limit says.
///
/// # Errors
///
/// [`BackupError`] when a file will not read, the archive will not be written,
/// or the name is already taken. Nothing in the save is touched either way.
pub fn take(folder: &Path, files: &[SaveFile], keep: usize) -> Result<Backup, BackupError> {
    take_at(folder, files, &stamp_now(), keep)
}

/// [`take`], with the stamp supplied rather than read off the clock.
///
/// Split out so the refusal below can be reached by a test. Racing the clock to
/// produce a collision would be a test that passes by not arriving.
fn take_at(
    folder: &Path,
    files: &[SaveFile],
    stamp: &str,
    keep: usize,
) -> Result<Backup, BackupError> {
    let path = destination(folder, stamp);
    if path.exists() {
        return Err(BackupError::NameTaken { path });
    }

    let file = std::fs::File::create(&path).map_err(|source| BackupError::Unwritable {
        path: path.clone(),
        source,
    })?;
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(COMPRESSION));
    let mut writer = zip::ZipWriter::new(std::io::BufWriter::new(file));

    for entry in files.iter().filter(|file| belongs(file)) {
        let bytes = std::fs::read(&entry.path).map_err(|source| BackupError::Unreadable {
            path: entry.path.clone(),
            source,
        })?;
        writer.start_file(entry.name(), options)?;
        writer
            .write_all(&bytes)
            .map_err(|source| BackupError::Unwritable {
                path: path.clone(),
                source,
            })?;
    }
    writer.finish()?;

    let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    Ok(Backup {
        pruned: prune(folder, keep),
        path,
        bytes,
    })
}

/// Every backup of the slot at `folder`, oldest first.
///
/// Found by name rather than by reading each file's timestamp, which is what
/// the UTC stamp buys: the names sort lexicographically in the order they were
/// taken.
pub fn existing(folder: &Path) -> Vec<PathBuf> {
    let Some(slot) = folder.file_name().and_then(|name| name.to_str()) else {
        return Vec::new();
    };
    let parent = folder.parent().unwrap_or(folder);
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let prefix = format!("{slot}.");
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".zip"))
        })
        .collect();
    found.sort();
    found
}

/// What each slot under `parent` is spending on backups, from one scan.
///
/// Keyed by the slot's folder name, which is the prefix its backups carry.
/// A slot with no copies is absent rather than present at zero, so a caller
/// draws nothing rather than a row of zeroes for a save nobody has edited.
///
/// One scan of `parent`, so a caller with many slots reads the directory once.
pub fn sizes_under(parent: &Path) -> BTreeMap<String, Spend> {
    let mut found: BTreeMap<String, Spend> = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(parent) else {
        return found;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        // `slot.stamp.zip`, so the slot is everything before the stamp. Split
        // from the right: a slot folder's own name may carry dots, and every
        // engine-written one carries a space and a dash.
        let Some(stem) = name.strip_suffix(".zip") else {
            continue;
        };
        let Some((slot, _stamp)) = stem.rsplit_once('.') else {
            continue;
        };
        let bytes = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        let spend = found.entry(slot.to_owned()).or_default();
        spend.copies += 1;
        spend.bytes += bytes;
    }
    found
}

/// What one slot's backups come to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spend {
    /// How many copies there are.
    pub copies: usize,
    /// What they come to on disk.
    pub bytes: u64,
}

/// Deletes all but the most recent `keep`, returning what went.
///
/// Never touches the newest, whatever the limit is set to. A limit of zero
/// leaving a slot with no copy at all would be the one setting that makes this
/// feature worse than not having it.
fn prune(folder: &Path, keep: usize) -> Vec<PathBuf> {
    let all = existing(folder);
    let keep = keep.max(1);
    if all.len() <= keep {
        return Vec::new();
    }
    all[..all.len() - keep]
        .iter()
        .filter(|path| std::fs::remove_file(path).is_ok())
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slot folder with the shapes the policy distinguishes.
    fn slot(root: &Path) -> (PathBuf, Vec<SaveFile>) {
        let folder = root.join("000000 - QUICKSAVE");
        std::fs::create_dir_all(&folder).expect("create the slot");
        let mut files = Vec::new();
        for (name, kind) in [
            ("SAVEGAME.sav", SaveFileKind::Archive),
            ("savenfo.res", SaveFileKind::Sidecar),
            ("CORRUPT.res", SaveFileKind::Marker),
            ("notes.txt", SaveFileKind::Unrecognised),
            ("savenfo.res.rakata-new", SaveFileKind::Leftover),
        ] {
            let path = folder.join(name);
            std::fs::write(&path, name.repeat(64)).expect("write");
            files.push(SaveFile { path, kind });
        }
        (folder, files)
    }

    fn names_in(archive: &Path) -> Vec<String> {
        let file = std::fs::File::open(archive).expect("open the backup");
        let mut zip = zip::ZipArchive::new(file).expect("a zip");
        (0..zip.len())
            .map(|at| zip.by_index(at).expect("an entry").name().to_owned())
            .collect()
    }

    /// The save's own classification decides what is copied, and the one
    /// exclusion is the temp a failed commit left.
    #[test]
    fn a_backup_carries_the_save_and_not_the_debris() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let (folder, files) = slot(temp.path());

        let backup = take(&folder, &files, DEFAULT_KEEP_PER_SLOT).expect("a backup");
        assert!(backup.bytes > 0, "an empty archive is not a copy");
        assert_eq!(backup.path.parent(), folder.parent(), "beside the slot");

        let mut carried = names_in(&backup.path);
        carried.sort();
        assert_eq!(
            carried,
            ["CORRUPT.res", "SAVEGAME.sav", "notes.txt", "savenfo.res"],
            "the marker and the unrecognised file are part of the save; the temp is not"
        );
    }

    /// A zip beside the slot rather than a folder inside `Saves`, because the
    /// engine's load menu lists folders carrying `savenfo.res` and would show a
    /// directory copy as a save the player never took.
    #[test]
    fn a_backup_is_not_a_folder_the_load_menu_would_list() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let (folder, files) = slot(temp.path());
        let backup = take(&folder, &files, DEFAULT_KEEP_PER_SLOT).expect("a backup");

        assert!(backup.path.is_file());
        assert_eq!(
            backup.path.extension().and_then(|e| e.to_str()),
            Some("zip")
        );
        // Nothing new landed inside the slot, so the save folder still holds
        // only what the engine put there.
        let inside: Vec<String> = std::fs::read_dir(&folder)
            .expect("read")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(inside.len(), files.len(), "{inside:?}");
    }

    /// Names sort in the order the backups were taken, which is what makes
    /// retention a truncation rather than a metadata read.
    #[test]
    fn backups_sort_by_name_in_the_order_they_were_taken() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let (folder, files) = slot(temp.path());

        let mut taken = Vec::new();
        for _ in 0..3 {
            taken.push(
                take(&folder, &files, DEFAULT_KEEP_PER_SLOT)
                    .expect("a backup")
                    .path,
            );
            // The stamp is millisecond resolution, so two copies inside one
            // millisecond would collide. This is a test forcing distinct
            // stamps, not a delay the write path has.
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            existing(&folder),
            taken,
            "listing disagrees with the order taken"
        );
    }

    /// Retention keeps the most recent and drops the rest, and only ever runs
    /// once a copy has been written.
    #[test]
    fn retention_drops_the_oldest_and_keeps_the_newest() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let (folder, files) = slot(temp.path());

        let mut taken = Vec::new();
        for _ in 0..DEFAULT_KEEP_PER_SLOT + 3 {
            taken.push(
                take(&folder, &files, DEFAULT_KEEP_PER_SLOT)
                    .expect("a backup")
                    .path,
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        let left = existing(&folder);
        assert_eq!(left.len(), DEFAULT_KEEP_PER_SLOT);
        assert_eq!(
            left.last(),
            taken.last(),
            "the most recent backup was pruned"
        );
        assert!(!left.contains(&taken[0]), "the oldest survived the limit");
    }

    /// A name already in use is refused rather than overwritten. The stamp
    /// makes this implausible; the cost of being wrong is somebody's only good
    /// copy.
    ///
    /// Reached by supplying the stamp rather than by racing the clock, so this
    /// asserts the refusal ran rather than that a collision failed to happen.
    #[test]
    fn a_backup_never_overwrites_one_that_is_there() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let (folder, files) = slot(temp.path());
        let stamp = "20260826T134502123Z";
        let path = destination(&folder, stamp);
        std::fs::write(&path, b"an earlier copy").expect("write");

        let refused = take_at(&folder, &files, stamp, DEFAULT_KEEP_PER_SLOT);
        assert!(
            matches!(&refused, Err(BackupError::NameTaken { path: at }) if at == &path),
            "{refused:?}"
        );
        assert_eq!(
            std::fs::read(&path).expect("read"),
            b"an earlier copy",
            "the earlier copy was overwritten"
        );

        // The same stamp one directory over is a different name, so the
        // refusal is about the file rather than about the stamp.
        let (other, other_files) = slot(&temp.path().join("elsewhere"));
        assert!(take_at(&other, &other_files, stamp, DEFAULT_KEEP_PER_SLOT).is_ok());
    }

    /// The scan attributes each copy to the slot whose name it carries, and
    /// counts only backups.
    ///
    /// The slot names the engine writes carry spaces and a dash, and one of
    /// this folder's other inhabitants is the save folder itself.
    #[test]
    fn the_scan_totals_each_slots_copies_and_nothing_else() {
        let temp = tempfile::TempDir::new().expect("tempdir");
        let (quick, files) = slot(temp.path());
        take(&quick, &files, DEFAULT_KEEP_PER_SLOT).expect("a backup");
        std::thread::sleep(std::time::Duration::from_millis(2));
        take(&quick, &files, DEFAULT_KEEP_PER_SLOT).expect("a second");

        let (auto, auto_files) = {
            let folder = temp.path().join("000001 - AUTOSAVE");
            std::fs::create_dir_all(&folder).expect("create the slot");
            let (_, files) = slot(temp.path());
            (folder, files)
        };
        take(&auto, &auto_files, DEFAULT_KEEP_PER_SLOT).expect("a backup");

        // Neither a backup nor named like one.
        std::fs::write(temp.path().join("notes.txt"), b"not a copy").expect("write");
        std::fs::write(temp.path().join("stray.zip"), b"no stamp").expect("write");

        let spend = sizes_under(temp.path());
        assert_eq!(
            spend.keys().collect::<Vec<_>>(),
            vec!["000000 - QUICKSAVE", "000001 - AUTOSAVE"],
            "the scan attributed a file to something that is not a slot"
        );
        assert_eq!(spend["000000 - QUICKSAVE"].copies, 2);
        assert_eq!(spend["000001 - AUTOSAVE"].copies, 1);
        assert!(
            spend["000000 - QUICKSAVE"].bytes > spend["000001 - AUTOSAVE"].bytes,
            "two copies do not total more than one"
        );
    }
}
