//! A mod as it was downloaded: a folder, or the archive it arrived in.
//!
//! # Unpacked to a temporary folder, then treated as any other payload
//!
//! Everything above this works on paths: the classifier reads extensions, the
//! plan reads names, and [`place`](crate::place) reads bytes off disk. An
//! archive becomes a directory once and the rest of the crate never learns it
//! was one.
//!
//! The folder goes away when the [`Unpacked`] is dropped, so a mod somebody
//! opened and did not install leaves nothing behind.
//!
//! # The caller says where that folder goes
//!
//! Not the system temporary directory. On a Linux desktop that is commonly a
//! tmpfs sized against RAM, and mod archives are not all small: the corpus this
//! was measured on holds a 17 GB one against a 16 GB `/tmp`. Unpacking there
//! fills memory and then fails. The caller knows which disk it has room on.
//!
//! # An entry names where it goes, and is not believed
//!
//! An archive entry is a string chosen by whoever built the archive, and
//! `../../../.bashrc` is a legal string. Every entry is resolved into the
//! unpack folder a component at a time and anything that is not a plain name
//! stops the unpack, so no archive can write outside the folder made for it.
//!
//! # Separators are normalised before anything looks at them
//!
//! Zip entries are specified to use `/`. RAR stores `\`, and archives built on
//! Windows carry that through. On Linux a `\` is an ordinary character in a
//! filename, so an unnormalised RAR entry unpacks to one file called
//! `override\thing.tpc` rather than to `thing.tpc` in a folder, and installs
//! under that name.
//!
//! # Which codecs
//!
//! Across the mod archives measured, zip carries Deflate and Stored, and 7z
//! carries LZMA and LZMA2 under the BCJ, BCJ2 and Delta filters. The
//! dependencies are cut to that, so an archive using anything else fails to
//! unpack rather than silently producing nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Component, Path, PathBuf};

use tempfile::TempDir;

/// How far an unpack has got, in bytes of unpacked content.
///
/// Bytes rather than entries, because a mod is usually a few large textures
/// beside a lot of small files and a count of entries moves in the wrong
/// places. The total is what the archive's own index claims, which is read
/// before anything is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// Bytes written so far.
    pub done: u64,
    /// Bytes the archive says it holds.
    pub total: u64,
}

impl Progress {
    /// How far along, between zero and one.
    ///
    /// `None` when the archive claimed nothing, which an empty one does and a
    /// damaged index can. A caller showing a bar has to have something else to
    /// show for that case anyway, since the work still takes time.
    pub fn fraction(self) -> Option<f32> {
        if self.total == 0 {
            return None;
        }
        // Clamped, because the claim is the archive's own and a member can be
        // longer than its index says.
        let done = self.done.min(self.total);
        // Per mille in integers, which is finer than a bar renders and needs no
        // float wide enough to hold a byte count.
        let parts = done.saturating_mul(1_000) / self.total;
        Some(f32::from(u16::try_from(parts).unwrap_or(1_000)) / 1_000.0)
    }
}

/// A payload's files on disk, and whatever keeps them there.
#[derive(Debug)]
pub struct Unpacked {
    /// The directory holding the files, and whatever keeps it there.
    root: Root,
    /// The archive and what it said it holds, when there was one.
    from: Option<Archive>,
    /// Every file, in the order the payload gave them.
    files: Vec<PathBuf>,
}

/// Where a payload's files are, and who owns that.
#[derive(Debug)]
enum Root {
    /// A directory somebody pointed at, which this does not own.
    Given(PathBuf),
    /// A folder made for an archive's content.
    ///
    /// Removed when this goes, so it has to outlive every path taken from it.
    Made(TempDir),
}

impl Root {
    /// The directory itself.
    fn path(&self) -> &Path {
        match self {
            Self::Given(path) => path,
            Self::Made(temp) => temp.path(),
        }
    }
}

/// One thing a payload holds.
#[derive(Debug, Clone)]
struct Held {
    /// Where its bytes go, under the payload root.
    at: PathBuf,
    /// What the archive calls it, which is what asks the reader for it.
    named: String,
    /// How large the index says it is.
    size: u64,
}

/// An archive, and what its index said, before any of it was written.
#[derive(Debug)]
struct Archive {
    /// The archive itself.
    path: PathBuf,
    /// Which reader opens it.
    packed: Packed,
    /// What it holds.
    held: Vec<Held>,
    /// Which of those have been written out.
    written: BTreeSet<PathBuf>,
}

impl Unpacked {
    /// Opens a payload and reads what it holds, without unpacking anything.
    ///
    /// A directory is walked where it sits. An archive has its index read,
    /// which decompresses nothing: the paths this answers are where each entry
    /// *will* be once somebody asks for it, under a folder made in
    /// `scratch_in`. [`realise`](Self::realise) is what puts bytes there.
    ///
    /// # Errors
    ///
    /// [`PayloadError::NotAPayload`] for a file that is not an archive this
    /// reads, [`PayloadError::Escapes`] for an entry naming somewhere outside
    /// the unpack folder, [`PayloadError::Unpack`] for an index that will not
    /// read, and [`PayloadError::Io`] for anything the filesystem refused.
    pub fn listed(path: &Path, scratch_in: &Path) -> Result<Self, PayloadError> {
        if path.is_dir() {
            let files =
                rakata_core::fs::files_beneath(path).map_err(|source| PayloadError::Io {
                    path: path.to_path_buf(),
                    source,
                })?;
            return Ok(Self {
                root: Root::Given(path.to_path_buf()),
                from: None,
                files,
            });
        }
        let packed = Packed::of(path)?;
        let scratch = |source| PayloadError::Io {
            path: scratch_in.to_path_buf(),
            source,
        };
        fs::create_dir_all(scratch_in).map_err(scratch)?;
        let into = TempDir::new_in(scratch_in).map_err(scratch)?;

        let held = match packed {
            Packed::Zip => index_zip(path, into.path()),
            Packed::SevenZip => index_seven_zip(path, into.path()),
            Packed::Rar => index_rar(path, into.path()),
        }?;
        Ok(Self {
            root: Root::Made(into),
            files: held.iter().map(|one| one.at.clone()).collect(),
            from: Some(Archive {
                path: path.to_path_buf(),
                packed,
                held,
                written: BTreeSet::new(),
            }),
        })
    }

    /// Opens a payload and unpacks all of it.
    ///
    /// # Errors
    ///
    /// The same as [`listed`](Self::listed) and [`realise`](Self::realise).
    pub fn open(path: &Path, scratch_in: &Path) -> Result<Self, PayloadError> {
        Self::open_reporting(path, scratch_in, &mut |_| true)
    }

    /// The same, saying how far along it is as it goes.
    ///
    /// # Errors
    ///
    /// The same as [`open`](Self::open).
    pub fn open_reporting(
        path: &Path,
        scratch_in: &Path,
        report: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<Self, PayloadError> {
        let mut opened = Self::listed(path, scratch_in)?;
        let all = opened.files.clone();
        opened.realise(&all, report)?;
        Ok(opened)
    }

    /// The directory the payload's files are in.
    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// Every file the payload holds, whether or not its bytes are there yet.
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// Whether these files came out of an archive.
    pub fn came_from_an_archive(&self) -> bool {
        self.from.is_some()
    }

    /// How large the payload says it is, in bytes of content.
    pub fn claimed(&self) -> u64 {
        self.from
            .as_ref()
            .map_or(0, |archive| archive.held.iter().map(|one| one.size).sum())
    }

    /// Puts the bytes of `wanted` on disk.
    ///
    /// Does nothing for a payload that is already a directory, and nothing for
    /// entries written by an earlier call. Anything in `wanted` the payload
    /// does not hold is ignored, since the caller's list is a selection out of
    /// what this handed it.
    ///
    /// # Errors
    ///
    /// [`PayloadError::Unpack`] for an archive that will not decode and
    /// [`PayloadError::Io`] for anything the filesystem refused, including the
    /// scratch directory running out of room.
    pub fn realise(
        &mut self,
        wanted: &[PathBuf],
        report: &mut dyn FnMut(Progress) -> bool,
    ) -> Result<(), PayloadError> {
        let Some(archive) = self.from.as_mut() else {
            return Ok(());
        };
        let asked: BTreeSet<&Path> = wanted.iter().map(PathBuf::as_path).collect();
        let missing: Vec<Held> = archive
            .held
            .iter()
            .filter(|one| asked.contains(one.at.as_path()) && !archive.written.contains(&one.at))
            .cloned()
            .collect();
        if missing.is_empty() {
            return Ok(());
        }

        let mut telling = Telling::of(missing.iter().map(|one| one.size).sum(), report);
        match archive.packed {
            Packed::Zip => extract_zip(&archive.path, &missing, &mut telling),
            Packed::SevenZip => extract_seven_zip(&archive.path, &missing, &mut telling),
            Packed::Rar => extract_rar(&archive.path, &missing, &mut telling),
        }?;
        telling.finish();
        archive
            .written
            .extend(missing.into_iter().map(|one| one.at));
        Ok(())
    }
}

/// An archive format, as the file's own first bytes name it.
///
/// Read from the bytes rather than the extension. A `.zip` that is really a 7z
/// is what a mod host serves when somebody renamed it before uploading, and the
/// extension is the part a person typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packed {
    /// Deflate or stored entries in a zip container.
    Zip,
    /// A 7z container.
    SevenZip,
    /// A RAR container, either version.
    Rar,
}

impl Packed {
    /// What `path` is, by its first bytes.
    ///
    /// # Errors
    ///
    /// [`PayloadError::NotAPayload`] when nothing recognises it, and
    /// [`PayloadError::Io`] when the file will not open.
    pub fn of(path: &Path) -> Result<Self, PayloadError> {
        let mut head = [0_u8; 8];
        let mut file = File::open(path).map_err(|source| PayloadError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        // A short read is not an error here. An eight byte file matches nothing
        // and falls through to the same answer as an unrecognised one.
        let read = read_up_to(&mut file, &mut head).map_err(|source| PayloadError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_magic(&head[..read]).ok_or_else(|| PayloadError::NotAPayload(path.to_path_buf()))
    }

    /// What these leading bytes are, if anything.
    fn from_magic(head: &[u8]) -> Option<Self> {
        // Local file header, end of central directory, and the spanned marker.
        // A zip written in one pass starts with the first; an empty one and a
        // split one start with the others.
        const ZIP: [&[u8]; 3] = [b"PK\x03\x04", b"PK\x05\x06", b"PK\x07\x08"];
        const SEVEN_ZIP: &[u8] = b"7z\xbc\xaf\x27\x1c";
        // Shared by RAR 4 and RAR 5, which differ in the bytes after it.
        const RAR: &[u8] = b"Rar!\x1a\x07";

        if ZIP.iter().any(|magic| head.starts_with(magic)) {
            return Some(Self::Zip);
        }
        if head.starts_with(SEVEN_ZIP) {
            return Some(Self::SevenZip);
        }
        if head.starts_with(RAR) {
            return Some(Self::Rar);
        }
        None
    }
}

/// Fills as much of `into` as the file has.
fn read_up_to(from: &mut impl Read, into: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < into.len() {
        match from.read(&mut into[filled..])? {
            0 => break,
            got => filled += got,
        }
    }
    Ok(filled)
}

/// Where an archive entry called `named` may be written under `root`.
///
/// `None` for anything that is not a sequence of plain names: an absolute path,
/// a `..`, a Windows drive letter. Those are the shapes that reach outside the
/// folder, and an archive holding one is refused rather than sanitised, since a
/// mod whose files land somewhere unexpected is not one to install quietly.
fn beneath(root: &Path, named: &str) -> Option<PathBuf> {
    let mut out = root.to_path_buf();
    for part in named.replace('\\', "/").split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        let mut components = Path::new(part).components();
        match (components.next(), components.next()) {
            (Some(Component::Normal(name)), None) => out.push(name),
            _ => return None,
        }
    }
    (out != root).then_some(out)
}

/// Counts what has been written and says so as it goes.
///
/// Reports while a file is being written rather than after it, so an archive
/// whose content is one large texture moves the bar rather than sitting at zero
/// and then finishing.
struct Telling<'a> {
    done: u64,
    total: u64,
    /// Bytes since the last report, against [`REPORT_EVERY`].
    pending: u64,
    /// Set once the caller has asked for this to stop.
    stopped: bool,
    report: &'a mut dyn FnMut(Progress) -> bool,
}

/// How much is written between reports.
///
/// Arbitrary. It has to be small enough that a bar moves while one large file
/// is being written, and large enough that a payload of thousands of small files
/// does not spend its time on the callback.
const REPORT_EVERY: u64 = 512 * 1024;

impl<'a> Telling<'a> {
    /// Starts at nothing done, against a total the archive claimed.
    fn of(total: u64, report: &'a mut dyn FnMut(Progress) -> bool) -> Self {
        let stopped = !report(Progress { done: 0, total });
        Self {
            done: 0,
            total,
            pending: 0,
            stopped,
            report,
        }
    }

    /// A writer that counts what goes through it.
    fn writing<W: io::Write>(&mut self, out: W) -> Counting<'_, 'a, W> {
        Counting { out, telling: self }
    }

    /// Adds `bytes`, reporting once enough has built up.
    fn advance(&mut self, bytes: u64) {
        self.done += bytes;
        self.pending += bytes;
        if self.pending >= REPORT_EVERY {
            self.finish();
        }
    }

    /// Adds `bytes` and reports whatever has built up.
    ///
    /// For the reader that writes the file itself, where there is nothing to
    /// count through and the entry's own size is all there is to go on.
    fn advance_and_report(&mut self, bytes: u64) {
        self.done += bytes;
        self.finish();
    }

    /// Reports what has been written, whether or not enough has built up.
    ///
    /// Called once the unpack is over. Without it the last report is at the
    /// most recent threshold and everything after it is never mentioned, so a
    /// bar stops a little short of full on every archive.
    fn finish(&mut self) {
        self.pending = 0;
        // The same call answers both: a caller is told where this has got to
        // and says whether to carry on, at the one cadence.
        if !(self.report)(Progress {
            done: self.done,
            total: self.total,
        }) {
            self.stopped = true;
        }
    }
}

/// A writer that adds what it passes on to a [`Telling`].
struct Counting<'t, 'r, W> {
    out: W,
    telling: &'t mut Telling<'r>,
}

impl<W: io::Write> io::Write for Counting<'_, '_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.telling.stopped {
            // The only way out of `io::copy` mid-file. Which error it is does
            // not reach anybody: the caller reads the flag and answers
            // `PayloadError::Stopped`.
            return Err(io::Error::other("asked to stop"));
        }
        let wrote = self.out.write(buf)?;
        self.telling.advance(wrote.try_into().unwrap_or(u64::MAX));
        Ok(wrote)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Creates the parent directories for a file about to be written.
fn make_room(for_file: &Path) -> io::Result<()> {
    match for_file.parent() {
        Some(parent) => fs::create_dir_all(parent),
        None => Ok(()),
    }
}

/// Reads a zip's index, decompressing nothing.
fn index_zip(from: &Path, into: &Path) -> Result<Vec<Held>, PayloadError> {
    let file = File::open(from).map_err(|source| PayloadError::Io {
        path: from.to_path_buf(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|error| PayloadError::unpack(from, &error))?;

    // A loop rather than a chain, since each entry borrows the archive.
    let mut held = Vec::new();
    for at in 0..archive.len() {
        let entry = archive
            .by_index(at)
            .map_err(|error| PayloadError::unpack(from, &error))?;
        if entry.is_dir() {
            continue;
        }
        let named = entry.name().to_owned();
        held.push(Held {
            at: beneath(into, &named).ok_or_else(|| PayloadError::escapes(from, &named))?,
            size: entry.size(),
            named,
        });
    }
    Ok(held)
}

/// Writes the named entries of a zip out.
fn extract_zip(from: &Path, wanted: &[Held], telling: &mut Telling) -> Result<(), PayloadError> {
    let io = |source| PayloadError::Io {
        path: from.to_path_buf(),
        source,
    };
    let file = File::open(from).map_err(io)?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|error| PayloadError::unpack(from, &error))?;

    for one in wanted {
        if telling.stopped {
            return Err(PayloadError::Stopped);
        }
        let mut entry = archive
            .by_name(&one.named)
            .map_err(|error| PayloadError::unpack(from, &error))?;
        make_room(&one.at).map_err(io)?;
        let out = File::create(&one.at).map_err(io)?;
        let copied = io::copy(&mut entry, &mut telling.writing(out));
        if telling.stopped {
            // Whatever landed is a fragment of a file, and the reading pane
            // would show it as the file.
            let _ = fs::remove_file(&one.at);
            return Err(PayloadError::Stopped);
        }
        copied.map_err(io)?;
    }
    Ok(())
}

/// Reads a 7z's index, decompressing nothing.
fn index_seven_zip(from: &Path, into: &Path) -> Result<Vec<Held>, PayloadError> {
    let file = File::open(from).map_err(|source| PayloadError::Io {
        path: from.to_path_buf(),
        source,
    })?;
    let reader =
        sevenz_rust2::ArchiveReader::new(BufReader::new(file), sevenz_rust2::Password::empty())
            .map_err(|error| PayloadError::unpack(from, &error))?;

    reader
        .archive()
        .files
        .iter()
        .filter(|entry| !entry.is_directory())
        .map(|entry| {
            Ok(Held {
                at: beneath(into, &entry.name)
                    .ok_or_else(|| PayloadError::escapes(from, &entry.name))?,
                named: entry.name.clone(),
                size: entry.size,
            })
        })
        .collect()
}

/// Writes the named entries of a 7z out.
///
/// Walks the whole archive rather than seeking to each entry. A 7z packs its
/// members into shared compressed blocks, so reaching one in the middle means
/// decoding what precedes it either way.
fn extract_seven_zip(
    from: &Path,
    wanted: &[Held],
    telling: &mut Telling,
) -> Result<(), PayloadError> {
    let io = |source| PayloadError::Io {
        path: from.to_path_buf(),
        source,
    };
    let file = File::open(from).map_err(io)?;
    let mut reader =
        sevenz_rust2::ArchiveReader::new(BufReader::new(file), sevenz_rust2::Password::empty())
            .map_err(|error| PayloadError::unpack(from, &error))?;

    let by_name: BTreeMap<&str, &Path> = wanted
        .iter()
        .map(|one| (one.named.as_str(), one.at.as_path()))
        .collect();
    // The callback answers the library's error type, so ours is carried out
    // beside it and read once the walk has stopped.
    let mut stopped: Option<PayloadError> = None;
    let walked = reader.for_each_entries(|entry, source| {
        if telling.stopped {
            return Ok(false);
        }
        let Some(at) = by_name.get(entry.name.as_str()) else {
            return Ok(true);
        };
        let wrote = make_room(at).and_then(|()| {
            let out = File::create(at)?;
            io::copy(source, &mut telling.writing(out))
        });
        if telling.stopped {
            let _ = fs::remove_file(at);
            stopped = Some(PayloadError::Stopped);
            return Ok(false);
        }
        if let Err(error) = wrote {
            stopped = Some(io(error));
            return Ok(false);
        }
        Ok(true)
    });

    if let Some(error) = stopped {
        return Err(error);
    }
    if telling.stopped {
        return Err(PayloadError::Stopped);
    }
    walked
        .map(|_| ())
        .map_err(|error| PayloadError::unpack(from, &error))
}

/// Reads a RAR's index, decompressing nothing.
///
/// Walks the headers, which carry each member's name and unpacked size.
fn index_rar(from: &Path, into: &Path) -> Result<Vec<Held>, PayloadError> {
    unrar::Archive::new(&from)
        .open_for_listing()
        .map_err(|error| PayloadError::unpack(from, &error))?
        .flatten()
        .filter(|entry| !entry.is_directory())
        .map(|entry| {
            // Through the string rather than the `PathBuf` the library hands
            // back, since a RAR built on Windows names its entries with `\` and
            // that is one component here and several there.
            let named = entry.filename.to_string_lossy().into_owned();
            Ok(Held {
                at: beneath(into, &named).ok_or_else(|| PayloadError::escapes(from, &named))?,
                size: entry.unpacked_size,
                named,
            })
        })
        .collect()
}

/// Writes the named entries of a RAR out.
///
/// Reports once per entry rather than as each is written: the reader writes the
/// file itself, so there is nothing to count bytes through and the entry's own
/// claimed size is what there is to go on.
fn extract_rar(from: &Path, wanted: &[Held], telling: &mut Telling) -> Result<(), PayloadError> {
    let by_name: BTreeMap<&str, &Path> = wanted
        .iter()
        .map(|one| (one.named.as_str(), one.at.as_path()))
        .collect();
    let mut open = unrar::Archive::new(&from)
        .open_for_processing()
        .map_err(|error| PayloadError::unpack(from, &error))?;

    while let Some(header) = open
        .read_header()
        .map_err(|error| PayloadError::unpack(from, &error))?
    {
        let entry = header.entry();
        let named = entry.filename.to_string_lossy().into_owned();
        let wrote = entry.unpacked_size;
        let Some(at) = by_name.get(named.as_str()).copied() else {
            open = header
                .skip()
                .map_err(|error| PayloadError::unpack(from, &error))?;
            continue;
        };
        make_room(at).map_err(|source| PayloadError::Io {
            path: from.to_path_buf(),
            source,
        })?;
        open = header
            .extract_to(at)
            .map_err(|error| PayloadError::unpack(from, &error))?;
        telling.advance_and_report(wrote);
    }
    Ok(())
}

/// A payload that could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum PayloadError {
    /// Not a directory, and not an archive whose first bytes were recognised.
    #[error("`{}` is not a mod folder, and is not a zip, 7z or rar archive", .0.display())]
    NotAPayload(PathBuf),
    /// An entry named somewhere outside the folder it was being unpacked into.
    #[error("`{}` holds an entry named `{entry}`, which points outside the folder \
             it unpacks into", .path.display())]
    Escapes {
        /// The archive.
        path: PathBuf,
        /// The entry, as the archive named it.
        entry: String,
    },
    /// The archive would not decode.
    #[error("`{}` would not unpack: {reason}", .path.display())]
    Unpack {
        /// The archive.
        path: PathBuf,
        /// What the reader said.
        reason: String,
    },
    /// Somebody asked for it to stop, and it did.
    ///
    /// Nothing is half written: the file being written when the answer came is
    /// removed, and every entry still owed is left for a later attempt.
    #[error("stopped before it finished")]
    Stopped,
    /// The filesystem refused something.
    #[error("`{}` could not be read: {source}", .path.display())]
    Io {
        /// What was being read or written.
        path: PathBuf,
        /// Why it did not happen.
        source: io::Error,
    },
}

impl PayloadError {
    /// An archive that would not decode, in the reader's own words.
    fn unpack(path: &Path, reason: &impl std::fmt::Display) -> Self {
        Self::Unpack {
            path: path.to_path_buf(),
            reason: reason.to_string(),
        }
    }

    /// An entry pointing outside the folder it unpacks into.
    fn escapes(path: &Path, entry: &str) -> Self {
        Self::Escapes {
            path: path.to_path_buf(),
            entry: entry.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_core::fs::files_beneath;

    /// Ordinary entries land under the folder, in the structure they name.
    #[test]
    fn an_entry_lands_where_it_says() {
        let root = Path::new("/tmp/unpacked");

        assert_eq!(
            beneath(root, "override/thing.tpc"),
            Some(PathBuf::from("/tmp/unpacked/override/thing.tpc"))
        );
        assert_eq!(
            beneath(root, "readme.txt"),
            Some(PathBuf::from("/tmp/unpacked/readme.txt"))
        );
    }

    /// A Windows separator is a separator, not part of a filename.
    ///
    /// RAR stores `\`, so an unnormalised entry unpacks to one file called
    /// `override\thing.tpc` and installs under that name.
    #[test]
    fn a_backslash_separates_rather_than_naming() {
        assert_eq!(
            beneath(Path::new("/tmp/unpacked"), "override\\thing.tpc"),
            Some(PathBuf::from("/tmp/unpacked/override/thing.tpc"))
        );
    }

    /// Nothing an archive names can reach outside the folder made for it.
    #[test]
    fn an_entry_cannot_point_outside_the_folder() {
        let root = Path::new("/tmp/unpacked");
        for named in [
            "../escaped.tpc",
            "override/../../escaped.tpc",
            "..\\escaped.tpc",
            "/etc/passwd",
            "C:\\Windows\\system32\\drivers\\etc\\hosts",
            "..",
            "",
        ] {
            let landed = beneath(root, named);
            assert!(
                landed.is_none_or(|path| path.starts_with(root) && path != root),
                "`{named}` was allowed"
            );
        }
    }

    /// The traversal cases are refused outright rather than being trimmed.
    ///
    /// Trimming a `..` leaves the file somewhere the archive did not ask for,
    /// under a name somebody then installs.
    #[test]
    fn a_traversal_is_refused_and_not_trimmed() {
        for named in ["../escaped.tpc", "override/../../escaped.tpc", ".."] {
            assert_eq!(beneath(Path::new("/tmp/unpacked"), named), None, "{named}");
        }
    }

    /// Each format is told apart by its own first bytes.
    #[test]
    fn a_container_is_named_by_its_magic() {
        assert_eq!(Packed::from_magic(b"PK\x03\x04rest"), Some(Packed::Zip));
        assert_eq!(Packed::from_magic(b"PK\x05\x06"), Some(Packed::Zip));
        assert_eq!(
            Packed::from_magic(b"7z\xbc\xaf\x27\x1c\x00\x04"),
            Some(Packed::SevenZip)
        );
        assert_eq!(Packed::from_magic(b"Rar!\x1a\x07\x00"), Some(Packed::Rar));
        assert_eq!(
            Packed::from_magic(b"Rar!\x1a\x07\x01\x00"),
            Some(Packed::Rar)
        );
    }

    /// Anything else is not an archive, including a file too short to say.
    #[test]
    fn nothing_else_is_taken_for_an_archive() {
        for head in [
            &b"2DA V2.b"[..],
            &b"BIFFV1  "[..],
            &b""[..],
            &b"PK"[..],
            &b"Rar"[..],
        ] {
            assert_eq!(Packed::from_magic(head), None, "{head:?} was taken for one");
        }
    }

    /// A directory is opened where it sits, and nothing is unpacked.
    #[test]
    fn a_folder_is_used_where_it_is() {
        let temp = TempDir::new().expect("tempdir");
        fs::write(temp.path().join("appearance.2da"), b"2DA V2.b").expect("write");

        let opened = Unpacked::open(temp.path(), temp.path()).expect("a directory opens");

        assert_eq!(opened.root(), temp.path());
        assert!(!opened.came_from_an_archive());
    }

    /// A file that is not an archive says so, naming itself.
    #[test]
    fn something_that_is_not_an_archive_is_refused() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("appearance.2da");
        fs::write(&path, b"2DA V2.b\nrows").expect("write");

        let error = Unpacked::open(&path, temp.path()).expect_err("it is refused");

        assert!(matches!(error, PayloadError::NotAPayload(_)), "{error}");
        assert!(error.to_string().contains("appearance.2da"), "{error}");
    }

    /// A zip's files come out, in the folders it named.
    #[test]
    fn a_zip_unpacks_into_its_own_folder() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[
                ("readme.txt", &b"read me"[..]),
                ("override/n_bastila.tpc", &b"texture"[..]),
            ],
        );

        let opened = Unpacked::open(&path, temp.path()).expect("it unpacks");

        assert!(opened.came_from_an_archive());
        assert_eq!(
            fs::read(opened.root().join("readme.txt")).expect("the readme"),
            b"read me"
        );
        assert_eq!(
            fs::read(opened.root().join("override/n_bastila.tpc")).expect("the texture"),
            b"texture"
        );
    }

    /// Progress reaches the total, and the total is what lands on disk.
    ///
    /// The total is the archive's own claim, so a bar drawn from it stops short
    /// of full or runs past it if the claim and the bytes disagree.
    #[test]
    fn progress_ends_at_the_bytes_that_were_written() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[
                ("readme.txt", &b"read me"[..]),
                ("override/n_bastila.tpc", &vec![7_u8; 40_000][..]),
                ("override/n_carth.tpc", &vec![9_u8; 25_000][..]),
            ],
        );

        let mut seen: Vec<Progress> = Vec::new();
        let opened = Unpacked::open_reporting(&path, &temp.path().join("scratch"), &mut |one| {
            seen.push(one);
            true
        })
        .expect("it unpacks");

        let landed: u64 = files_beneath(opened.root())
            .expect("the files")
            .iter()
            .map(|file| std::fs::metadata(file).expect("a size").len())
            .sum();
        let last = seen.last().copied().expect("nothing was reported");

        assert_eq!(last.total, landed, "the claim and the bytes disagree");
        assert_eq!(last.done, landed, "it stopped short of what it wrote");
    }

    /// The total is known before anything is written.
    ///
    /// A bar that starts at nothing over nothing has to guess, and the guess is
    /// what makes it jump when the real total arrives.
    #[test]
    fn the_total_is_reported_before_the_first_byte() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[("override/n_bastila.tpc", &vec![7_u8; 40_000][..])],
        );

        let mut seen: Vec<Progress> = Vec::new();
        Unpacked::open_reporting(&path, &temp.path().join("scratch"), &mut |one| {
            seen.push(one);
            true
        })
        .expect("it unpacks");

        let first = seen.first().copied().expect("nothing was reported");
        assert_eq!(first.done, 0, "it had written before it said the total");
        assert_eq!(first.total, 40_000);
    }

    /// A fraction is a fraction, and an empty archive has none to give.
    #[test]
    fn a_fraction_is_bounded_and_absent_when_nothing_is_claimed() {
        assert_eq!(Progress { done: 0, total: 0 }.fraction(), None);
        assert_eq!(
            Progress {
                done: 0,
                total: 100
            }
            .fraction(),
            Some(0.0)
        );
        assert_eq!(
            Progress {
                done: 50,
                total: 100
            }
            .fraction(),
            Some(0.5)
        );
        // Past the claim, which a member longer than its own index does.
        assert_eq!(
            Progress {
                done: 300,
                total: 100
            }
            .fraction(),
            Some(1.0)
        );
    }

    /// Listing an archive names everything and writes nothing.
    ///
    /// The whole point of it: a mod archive runs to gigabytes and somebody
    /// deciding whether to install it should not wait for a decompression to
    /// see what is in it.
    #[test]
    fn listing_names_every_file_without_writing_one() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[
                ("readme.txt", &b"read me"[..]),
                ("override/n_bastila.tpc", &vec![7_u8; 40_000][..]),
            ],
        );

        let listed = Unpacked::listed(&path, &temp.path().join("scratch")).expect("it lists");

        let named: Vec<&Path> = listed
            .files()
            .iter()
            .map(|file| file.strip_prefix(listed.root()).expect("under the root"))
            .collect();
        assert_eq!(
            named,
            [Path::new("readme.txt"), Path::new("override/n_bastila.tpc")]
        );
        assert_eq!(listed.claimed(), 40_007);
        for file in listed.files() {
            assert!(!file.exists(), "listing wrote {}", file.display());
        }
    }

    /// Asking for some of them writes those and leaves the rest alone.
    #[test]
    fn realising_a_selection_writes_only_what_was_asked_for() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[
                ("readme.txt", &b"read me"[..]),
                ("override/n_bastila.tpc", &vec![7_u8; 40_000][..]),
                ("override/n_carth.tpc", &vec![9_u8; 25_000][..]),
            ],
        );
        let mut listed = Unpacked::listed(&path, &temp.path().join("scratch")).expect("it lists");
        let readme = listed.root().join("readme.txt");
        let bastila = listed.root().join("override/n_bastila.tpc");

        listed
            .realise(std::slice::from_ref(&readme), &mut |_| true)
            .expect("it writes the one asked for");

        assert_eq!(std::fs::read(&readme).expect("the readme"), b"read me");
        assert!(!bastila.exists(), "it wrote something nobody asked for");
    }

    /// Progress covers only what is left to write.
    ///
    /// A bar over the whole archive would sit at most of the way along before
    /// the work starts, for somebody who has already read the readme.
    #[test]
    fn realising_again_does_not_redo_what_is_already_there() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[
                ("readme.txt", &b"read me"[..]),
                ("override/n_bastila.tpc", &vec![7_u8; 40_000][..]),
            ],
        );
        let mut listed = Unpacked::listed(&path, &temp.path().join("scratch")).expect("it lists");
        let readme = listed.root().join("readme.txt");
        let all = listed.files().to_vec();

        listed
            .realise(&[readme], &mut |_| true)
            .expect("the readme");
        let mut seen: Vec<Progress> = Vec::new();
        listed
            .realise(&all, &mut |one| {
                seen.push(one);
                true
            })
            .expect("the rest");

        let total = seen.first().copied().expect("nothing was reported").total;
        assert_eq!(total, 40_000, "the readme was counted again");
        for file in listed.files() {
            assert!(file.exists(), "{} is missing", file.display());
        }
    }

    /// Saying no to a report stops the unpack part way through a file.
    ///
    /// The case this exists for is one large file, where waiting for the
    /// current one to finish is the whole of the wait. So what is asserted is
    /// not that it stopped but that it stopped without decompressing the rest:
    /// the entry is far larger than the reporting interval, and what it got
    /// through has to stay near that interval rather than reaching the end.
    #[test]
    fn a_report_that_says_no_stops_part_way_through_a_file() {
        const ENTRY: usize = 8 * 1024 * 1024;

        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(&path, &[("override/n_bastila.tpc", &vec![7_u8; ENTRY][..])]);
        let mut listed = Unpacked::listed(&path, &temp.path().join("scratch")).expect("it lists");
        let all = listed.files().to_vec();

        // Yes to the opening report, no to every one after it.
        let mut seen: Vec<Progress> = Vec::new();
        let stopped = listed
            .realise(&all, &mut |one| {
                seen.push(one);
                seen.len() <= 1
            })
            .expect_err("it ran to the end");

        assert!(matches!(stopped, PayloadError::Stopped), "{stopped}");
        let got_through = seen.last().copied().expect("nothing was reported").done;
        assert!(
            got_through < REPORT_EVERY * 3,
            "it wrote {got_through} of {ENTRY} before stopping, so it finished the file first"
        );
        assert!(
            !all[0].exists(),
            "{} was left half written",
            all[0].display()
        );
    }

    /// What was stopped can be asked for again.
    #[test]
    fn what_was_stopped_is_not_counted_as_written() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(
            &path,
            &[("override/n_bastila.tpc", &vec![7_u8; 900_000][..])],
        );
        let mut listed = Unpacked::listed(&path, &temp.path().join("scratch")).expect("it lists");
        let all = listed.files().to_vec();

        let mut reports = 0;
        listed
            .realise(&all, &mut |_| {
                reports += 1;
                reports <= 1
            })
            .expect_err("it ran to the end");
        listed.realise(&all, &mut |_| true).expect("the second try");

        assert_eq!(
            std::fs::read(&all[0]).expect("the file").len(),
            900_000,
            "the second try did not write it"
        );
    }

    /// A payload that is a directory has everything from the start.
    #[test]
    fn a_directory_needs_nothing_realised() {
        let temp = TempDir::new().expect("tempdir");
        let mod_folder = temp.path().join("thing");
        fs::create_dir_all(&mod_folder).expect("create");
        fs::write(mod_folder.join("appearance.2da"), b"2DA V2.b").expect("write");

        let mut listed =
            Unpacked::listed(&mod_folder, &temp.path().join("scratch")).expect("it lists");
        let all = listed.files().to_vec();

        assert_eq!(all.len(), 1);
        assert!(all[0].exists());
        listed.realise(&all, &mut |_| true).expect("nothing to do");
        assert_eq!(listed.claimed(), 0, "a directory claims nothing to unpack");
    }

    /// The unpacked files go away with the payload.
    ///
    /// A session opening several mods to look at them would otherwise leave
    /// every one of them in the temporary directory until the machine reboots.
    #[test]
    fn what_was_unpacked_is_removed_when_it_is_dropped() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("mod.zip");
        write_zip(&path, &[("readme.txt", &b"read me"[..])]);

        let opened = Unpacked::open(&path, temp.path()).expect("it unpacks");
        let root = opened.root().to_path_buf();
        assert!(root.join("readme.txt").exists());

        drop(opened);
        assert!(!root.exists(), "the unpacked files outlived the payload");
    }

    /// A zip naming an entry outside the folder is refused, entry and all.
    ///
    /// The scratch folder is nested inside the test's own temporary directory,
    /// so where the entry aims is a path only this test could have created.
    /// Aimed at the shared temporary directory instead, the check passes or
    /// fails on what else has run on the machine.
    #[test]
    fn a_zip_that_points_outside_the_folder_is_refused() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("nasty.zip");
        write_zip(&path, &[("../../escaped.tpc", &b"elsewhere"[..])]);

        let error = Unpacked::open(&path, &temp.path().join("scratch")).expect_err("it is refused");

        assert!(matches!(error, PayloadError::Escapes { .. }), "{error}");
        assert!(error.to_string().contains("escaped.tpc"), "{error}");
        assert!(
            !temp.path().join("escaped.tpc").exists(),
            "the entry was written before it was refused"
        );
    }

    /// Writes a zip with the given entries, stored uncompressed.
    fn write_zip(at: &Path, entries: &[(&str, &[u8])]) {
        use std::io::Write;

        let file = File::create(at).expect("create");
        let mut writer = zip::ZipWriter::new(file);
        let stored: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in entries {
            // The raw name, since the traversal cases are the point and the
            // checked variant would refuse them at write time.
            writer.start_file(*name, stored).expect("start the entry");
            writer.write_all(bytes).expect("write the entry");
        }
        writer.finish().expect("finish");
    }
}
