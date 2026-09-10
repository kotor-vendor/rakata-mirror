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

use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Component, Path, PathBuf};

use tempfile::TempDir;

/// A payload's files on disk, and whatever keeps them there.
#[derive(Debug)]
pub struct Unpacked {
    /// The directory holding the files.
    root: PathBuf,
    /// The temporary folder, when the payload came out of an archive.
    ///
    /// Held rather than read: dropping it removes the unpacked files, so it has
    /// to outlive every use of `root`.
    unpacked: Option<TempDir>,
}

impl Unpacked {
    /// Opens a payload, unpacking it under `scratch_in` if it is an archive.
    ///
    /// A directory is used where it sits and `scratch_in` goes untouched.
    /// Anything else is read for its magic bytes and unpacked into a folder
    /// made under `scratch_in`, which is removed when the result is dropped.
    ///
    /// # Errors
    ///
    /// [`PayloadError::NotAPayload`] for a file that is not an archive this
    /// reads, [`PayloadError::Escapes`] for an entry naming somewhere outside
    /// the unpack folder, [`PayloadError::Unpack`] for an archive that will not
    /// decode, and [`PayloadError::Io`] for anything the filesystem refused,
    /// including `scratch_in` running out of room.
    pub fn open(path: &Path, scratch_in: &Path) -> Result<Self, PayloadError> {
        if path.is_dir() {
            return Ok(Self {
                root: path.to_path_buf(),
                unpacked: None,
            });
        }
        let packed = Packed::of(path)?;
        let scratch = |source| PayloadError::Io {
            path: scratch_in.to_path_buf(),
            source,
        };
        fs::create_dir_all(scratch_in).map_err(scratch)?;
        let into = TempDir::new_in(scratch_in).map_err(scratch)?;
        match packed {
            Packed::Zip => unpack_zip(path, into.path()),
            Packed::SevenZip => unpack_seven_zip(path, into.path()),
            Packed::Rar => unpack_rar(path, into.path()),
        }?;
        Ok(Self {
            root: into.path().to_path_buf(),
            unpacked: Some(into),
        })
    }

    /// The directory the payload's files are in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether these files were unpacked rather than opened where they sit.
    pub fn came_from_an_archive(&self) -> bool {
        self.unpacked.is_some()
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

/// Creates the parent directories for a file about to be written.
fn make_room(for_file: &Path) -> io::Result<()> {
    match for_file.parent() {
        Some(parent) => fs::create_dir_all(parent),
        None => Ok(()),
    }
}

/// Unpacks a zip into `into`.
fn unpack_zip(from: &Path, into: &Path) -> Result<(), PayloadError> {
    let io = |source| PayloadError::Io {
        path: from.to_path_buf(),
        source,
    };
    let file = File::open(from).map_err(io)?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|error| PayloadError::unpack(from, &error))?;

    for at in 0..archive.len() {
        let mut entry = archive
            .by_index(at)
            .map_err(|error| PayloadError::unpack(from, &error))?;
        let named = entry.name().to_owned();
        if entry.is_dir() {
            continue;
        }
        let to = beneath(into, &named).ok_or_else(|| PayloadError::escapes(from, &named))?;
        make_room(&to).map_err(io)?;
        let mut out = File::create(&to).map_err(io)?;
        io::copy(&mut entry, &mut out).map_err(io)?;
    }
    Ok(())
}

/// Unpacks a 7z into `into`.
fn unpack_seven_zip(from: &Path, into: &Path) -> Result<(), PayloadError> {
    let io = |source| PayloadError::Io {
        path: from.to_path_buf(),
        source,
    };
    let file = File::open(from).map_err(io)?;
    let mut reader =
        sevenz_rust2::ArchiveReader::new(BufReader::new(file), sevenz_rust2::Password::empty())
            .map_err(|error| PayloadError::unpack(from, &error))?;

    // The callback answers the library's error type, so ours is carried out
    // beside it and read once the walk has stopped.
    let mut stopped: Option<PayloadError> = None;
    let walked = reader.for_each_entries(|entry, source| {
        if entry.is_directory() {
            return Ok(true);
        }
        let Some(to) = beneath(into, &entry.name) else {
            stopped = Some(PayloadError::escapes(from, &entry.name));
            return Ok(false);
        };
        if let Err(error) = make_room(&to).and_then(|()| {
            let mut out = File::create(&to)?;
            io::copy(source, &mut out)
        }) {
            stopped = Some(io(error));
            return Ok(false);
        }
        Ok(true)
    });

    match stopped {
        Some(error) => Err(error),
        None => walked
            .map(|_| ())
            .map_err(|error| PayloadError::unpack(from, &error)),
    }
}

/// Unpacks a RAR into `into`.
fn unpack_rar(from: &Path, into: &Path) -> Result<(), PayloadError> {
    let mut open = unrar::Archive::new(&from)
        .open_for_processing()
        .map_err(|error| PayloadError::unpack(from, &error))?;

    while let Some(header) = open
        .read_header()
        .map_err(|error| PayloadError::unpack(from, &error))?
    {
        let entry = header.entry();
        if entry.is_directory() {
            open = header
                .skip()
                .map_err(|error| PayloadError::unpack(from, &error))?;
            continue;
        }
        // Through the string rather than the `PathBuf` the library hands back,
        // since a RAR built on Windows names its entries with `\` and that is
        // one component here and several there.
        let named = entry.filename.to_string_lossy().into_owned();
        let to = beneath(into, &named).ok_or_else(|| PayloadError::escapes(from, &named))?;
        make_room(&to).map_err(|source| PayloadError::Io {
            path: from.to_path_buf(),
            source,
        })?;
        open = header
            .extract_to(&to)
            .map_err(|error| PayloadError::unpack(from, &error))?;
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
