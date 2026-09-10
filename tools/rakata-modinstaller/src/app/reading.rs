//! Opening a file the mod shipped for a person rather than for the engine.
//!
//! # Why a readme is worth opening here
//!
//! Four fifths of mods do not say which of their files are content, and the one
//! that does say is the readme. Somebody deciding whether an alternative folder
//! is the light or the dark version, or which of two patches to take, is being
//! told in a file this tool otherwise marks as not content and hides.
//!
//! The same holds for the screenshots beside it. A retexture ships a picture of
//! itself, and that picture answers "is this the one I wanted" faster than the
//! prose does.
//!
//! # Rendered as what it is, not as bytes
//!
//! An RTF read as text is a screenful of `\fonttbl` and hex escapes with the
//! prose buried in it, and Markdown read as text is prose with `##` and `*`
//! scattered through. Both are what mods actually ship. Across the corpus
//! measured, RTF is about half as common as plain text and neither is rare.
//!
//! # Decoded as the engine's text, not as UTF-8
//!
//! These are written by people on Windows and carry Windows-1252 bytes: curly
//! quotes, dashes, accented names. Read as UTF-8 those become replacement
//! characters scattered through the prose, which reads as a corrupt file rather
//! than an ordinary readme. [`rakata_core::decode_text`] is what the rest of
//! this workspace reads the game's own text with.
//!
//! # A file that will not open says so
//!
//! Never a blank window. A pane with nothing in it reads as "there was nothing
//! to say", and here that would be indistinguishable from a file this could not
//! open.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui::Context;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use rakata_core::{decode_text, TextEncoding};
use rakata_ui::widgets::{NOTE, WRONG};

mod rtf;

/// How much prose will be read.
///
/// Nine in ten of the text files measured are under forty kilobytes and the
/// largest is a couple of megabytes, which is a log rather than a readme. This
/// is a bound on what the pane can lay out in one pass, not a claim about what
/// was worth writing.
const MOST_TEXT_BYTES: u64 = 2 * 1024 * 1024;

/// How much RTF will be read.
///
/// Higher than the prose bound because the format carries embedded pictures
/// inline as hex, so the file is a poor guide to how much text is in it. The
/// largest in the corpus is under two megabytes.
const MOST_RTF_BYTES: u64 = 8 * 1024 * 1024;

/// How large a picture will be opened.
///
/// The largest screenshot measured is under three megabytes. Well above that,
/// and far below a texture pack somebody renamed.
const MOST_PICTURE_BYTES: u64 = 16 * 1024 * 1024;

/// What a file turns out to hold.
enum Shown {
    /// Prose, with anything worth saying about how it was read.
    Text {
        /// The text itself.
        body: String,
        /// What happened on the way to it, when that changes how to read it.
        note: Option<String>,
    },
    /// Markdown, drawn as markup rather than as its source.
    Markdown(String),
    /// A picture, drawn from its path.
    Picture,
    /// Why there is nothing to show.
    Nothing(String),
}

/// A file opened for reading, and what came of it.
pub struct Reading {
    /// Which file.
    pub path: PathBuf,
    /// What it holds.
    shown: Shown,
    /// What the Markdown renderer keeps between frames.
    cache: CommonMarkCache,
}

impl Reading {
    /// Opens `path` and works out how to show it.
    ///
    /// Never fails: a file that will not read becomes the reason it will not,
    /// which is what the pane shows instead of nothing.
    pub fn open(path: &Path) -> Self {
        let shown = match Holds::of(path) {
            Some(holds) => read(path, holds),
            None => Shown::Nothing(
                "This is not a kind of file this can show. Text, Markdown, RTF \
                 and PNG or JPEG pictures are."
                    .to_owned(),
            ),
        };
        Self {
            path: path.to_path_buf(),
            shown,
            cache: CommonMarkCache::default(),
        }
    }
}

/// What a file is, by its extension.
///
/// Deliberately a short list rather than anything the resource table does not
/// name. A `.tpc` is also not content for a person, and offering to open it
/// would be offering nonsense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// Prose, as typed.
    Prose,
    /// Markdown.
    Markdown,
    /// Rich text.
    Rtf,
    /// A picture.
    Picture,
}

impl Holds {
    /// What `path`'s extension says it is, if anything this shows.
    fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "txt" | "nfo" | "ini" | "log" => Some(Self::Prose),
            "md" | "markdown" => Some(Self::Markdown),
            "rtf" => Some(Self::Rtf),
            // What the decoders are built with. The corpus holds one TIFF and
            // no GIF or WebP, and the `.tga` files in a mod are its textures.
            "png" | "jpg" | "jpeg" => Some(Self::Picture),
            _ => None,
        }
    }

    /// The most bytes worth reading for this kind.
    fn most_bytes(self) -> u64 {
        match self {
            Self::Prose | Self::Markdown => MOST_TEXT_BYTES,
            Self::Rtf => MOST_RTF_BYTES,
            Self::Picture => MOST_PICTURE_BYTES,
        }
    }
}

/// Whether a file is one somebody would open to look at.
pub fn is_readable(path: &Path) -> bool {
    Holds::of(path).is_some()
}

/// Reads `path` as `holds`, answering what to draw.
fn read(path: &Path, holds: Holds) -> Shown {
    let size = match std::fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(error) => return Shown::Nothing(error.to_string()),
    };
    if size > holds.most_bytes() {
        return Shown::Nothing(format!(
            "This is {size} bytes, which is more than this pane will open."
        ));
    }
    if holds == Holds::Picture {
        // Not read here. The picture is drawn from its own path by egui's file
        // loader, which decodes it once and keeps the texture.
        return Shown::Picture;
    }

    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return Shown::Nothing(error.to_string()),
    };
    // Windows-1252 rather than UTF-8, and never a lossy UTF-8 read: every byte
    // maps to a character in this encoding, so what comes out is what somebody
    // typed.
    let text = decode_text(&bytes, TextEncoding::Windows1252);

    match holds {
        Holds::Markdown => Shown::Markdown(text),
        Holds::Rtf => unwrap_rtf(text),
        Holds::Prose | Holds::Picture => Shown::Text {
            body: text,
            note: None,
        },
    }
}

/// Pulls the prose out of an RTF document.
///
/// A file the extractor got nothing out of is shown as it is, under a note. The
/// markup is ugly and the prose is still in it, which beats a pane that refuses
/// to show a readme somebody is looking for an answer in.
fn unwrap_rtf(source: String) -> Shown {
    if !rtf::is_rtf(&source) {
        // Prose under a `.rtf` name, which the corpus holds a couple of.
        return Shown::Text {
            body: source,
            note: None,
        };
    }
    let prose = rtf::text_of(&source);
    if prose.trim().is_empty() {
        return Shown::Text {
            note: Some(
                "This is rich text and nothing legible came out of it, so what follows \
                 is the file as it is, markup and all."
                    .to_owned(),
            ),
            body: source,
        };
    }
    Shown::Text {
        body: prose,
        note: None,
    }
}

/// Draws the reading pane.
///
/// Answers whether it is still open, so the caller can put it away.
pub fn render(ctx: &Context, reading: &mut Reading) -> bool {
    let mut open = true;
    let name = reading
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("this file");

    egui::Window::new(name)
        .open(&mut open)
        .resizable(true)
        .default_size([760.0, 600.0])
        .show(ctx, |ui| {
            ui.monospace(reading.path.display().to_string());
            ui.separator();
            let path = reading.path.clone();
            let cache = &mut reading.cache;
            match &reading.shown {
                Shown::Text { body, note } => {
                    if let Some(note) = note {
                        ui.colored_label(NOTE, note);
                    }
                    if body.trim().is_empty() {
                        ui.colored_label(NOTE, "This file is empty.");
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // Selectable, because the reason to open a readme is
                            // often to copy a name out of it.
                            ui.add(
                                egui::TextEdit::multiline(&mut body.as_str())
                                    .desired_width(f32::INFINITY)
                                    .font(egui::TextStyle::Monospace),
                            );
                        });
                }
                Shown::Markdown(body) => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            CommonMarkViewer::new().show(ui, cache, body);
                        });
                }
                Shown::Picture => {
                    egui::ScrollArea::both()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // The loader takes the path after the prefix as it
                            // stands, so a name with spaces in it needs no
                            // encoding.
                            ui.add(
                                egui::Image::new(format!("file://{}", path.display()))
                                    .max_width(ui.available_width())
                                    .fit_to_original_size(1.0),
                            );
                        });
                }
                Shown::Nothing(why) => {
                    ui.colored_label(WRONG, why);
                }
            }
        });
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use tempfile::TempDir;

    /// Files written to be looked at are offered, and game content is not.
    #[test]
    fn only_files_a_person_would_open_are_offered() {
        for name in [
            "readme.txt",
            "READ ME.TXT",
            "notes.rtf",
            "install.md",
            "screenshot.png",
            "preview.JPG",
        ] {
            assert!(is_readable(Path::new(name)), "{name} is not offered");
        }
        for name in [
            "appearance.2da",
            "n_bastila.tpc",
            "intro.bik",
            "noext",
            // A binary Word document decodes to noise, so offering it would be
            // offering a broken pane.
            "manual.doc",
        ] {
            assert!(!is_readable(Path::new(name)), "{name} is offered");
        }
    }

    /// Each kind is routed to the way it is drawn.
    #[test]
    fn each_kind_is_recognised_by_extension() {
        assert_eq!(Holds::of(Path::new("readme.txt")), Some(Holds::Prose));
        assert_eq!(Holds::of(Path::new("readme.MD")), Some(Holds::Markdown));
        assert_eq!(Holds::of(Path::new("readme.rtf")), Some(Holds::Rtf));
        assert_eq!(Holds::of(Path::new("shot.jpeg")), Some(Holds::Picture));
        assert_eq!(Holds::of(Path::new("shot.tga")), None);
    }

    /// A picture gets more room than prose does.
    ///
    /// One bound for all of them would either refuse an ordinary screenshot or
    /// let a two megabyte log into a pane that lays out every line of it.
    #[test]
    fn a_picture_is_allowed_more_bytes_than_prose() {
        assert!(Holds::Picture.most_bytes() > Holds::Prose.most_bytes());
        assert!(Holds::Rtf.most_bytes() > Holds::Prose.most_bytes());
    }

    /// Windows-1252 bytes come out as the characters somebody typed.
    ///
    /// Read as UTF-8 these are replacement characters scattered through the
    /// prose, which reads as a corrupt file rather than an ordinary readme.
    #[test]
    fn windows_text_is_not_mangled() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("readme.txt");
        // A curly apostrophe and an accented name, as a Windows editor writes
        // them: 0x92 and 0xE9 are not valid UTF-8 on their own.
        fs::write(
            &path,
            [b'J', b'o', b'l', b'e', b'e', 0x92, b's', b' ', 0xE9],
        )
        .expect("write");

        let Shown::Text { body, .. } = Reading::open(&path).shown else {
            panic!("a .txt was not read as prose");
        };

        assert!(
            body.contains('\u{2019}'),
            "the apostrophe was mangled: {body:?}"
        );
        assert!(
            body.contains('\u{00E9}'),
            "the accent was mangled: {body:?}"
        );
        assert!(
            !body.contains('\u{FFFD}'),
            "a replacement character reached the reader: {body:?}"
        );
    }

    /// Rich text comes out as its prose, without the markup around it.
    #[test]
    fn rich_text_is_unwrapped_into_prose() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("readme.rtf");
        fs::write(
            &path,
            br"{\rtf1\ansi\deff0{\fonttbl{\f0 Times New Roman;}}\f0\fs24 Install into Override.\par}",
        )
        .expect("write");

        let Shown::Text { body, note } = Reading::open(&path).shown else {
            panic!("an .rtf was not read as prose");
        };

        assert!(
            note.is_none(),
            "it parsed, so there is nothing to say: {note:?}"
        );
        assert!(body.contains("Install into Override."), "{body:?}");
        assert!(
            !body.contains("fonttbl") && !body.contains(r"\rtf1"),
            "the markup reached the reader: {body:?}"
        );
    }

    /// Rich text with nothing legible in it is shown as it is, under a note.
    ///
    /// A pane that refuses is worse than one that shows the markup and says
    /// why, since the prose is somewhere in there either way.
    #[test]
    fn rich_text_with_no_prose_in_it_is_shown_as_it_is() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("nothing.rtf");
        fs::write(&path, br"{\rtf1{\fonttbl{\f0 Arial;}}}").expect("write");

        let Shown::Text { body, note } = Reading::open(&path).shown else {
            panic!("an .rtf was not read as prose");
        };

        let note = note.expect("a document with no prose said nothing about it");
        assert!(note.contains("nothing legible"), "{note}");
        assert!(
            body.contains("fonttbl"),
            "the file itself was not shown: {body:?}"
        );
    }

    /// Markdown is kept as markup for the renderer rather than flattened.
    #[test]
    fn markdown_is_handed_to_the_renderer() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("readme.md");
        fs::write(&path, b"# Install\n\nDrop into `Override`.\n").expect("write");

        let Shown::Markdown(body) = Reading::open(&path).shown else {
            panic!("a .md was not read as markdown");
        };
        assert!(body.starts_with("# Install"), "{body:?}");
    }

    /// A picture is not read into memory here.
    #[test]
    fn a_picture_is_left_for_the_loader() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("shot.png");
        fs::write(&path, b"\x89PNG\r\n\x1a\n").expect("write");

        assert!(matches!(Reading::open(&path).shown, Shown::Picture));
    }

    /// Something far too big says so rather than being read.
    #[test]
    fn something_far_too_big_is_refused_with_its_size() {
        let temp = TempDir::new().expect("tempdir");
        let path = temp.path().join("huge.txt");
        fs::write(
            &path,
            vec![0_u8; (MOST_TEXT_BYTES + 1).try_into().expect("fits")],
        )
        .expect("write");

        let Shown::Nothing(why) = Reading::open(&path).shown else {
            panic!("an oversized file was read");
        };
        assert!(why.contains("more than this pane will open"), "{why}");
    }

    /// A file that is not there is a reason rather than an empty pane.
    #[test]
    fn a_missing_file_gives_a_reason() {
        let temp = TempDir::new().expect("tempdir");
        let reading = Reading::open(&temp.path().join("gone.txt"));
        assert!(matches!(reading.shown, Shown::Nothing(_)));
    }
}
