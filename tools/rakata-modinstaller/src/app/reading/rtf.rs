//! Pulling the prose out of a rich text file.
//!
//! # What is wanted from an RTF here
//!
//! The words and where the lines break. Not the fonts, the colours, the tab
//! stops or the embedded pictures. A readme is read for what it says, and every
//! mod that ships one as RTF wrote it in WordPad.
//!
//! # Paragraph breaks are the part that matters
//!
//! `\par` is most of what makes a readme legible: the install steps are a list
//! and the credits are lines. Dropped, the whole file arrives as one paragraph
//! with words run together across what were line ends.
//!
//! # Groups that are not prose are skipped whole
//!
//! An RTF carries its font and colour tables, its generator, and any embedded
//! picture as ordinary groups in the same stream as the text. Those are named
//! by the control word that opens the group, and anything opening with `\*` is
//! by specification safe to skip.

use rakata_core::{decode_text, TextEncoding};

/// The groups whose contents are never prose.
///
/// Named by the control word that opens them. Not exhaustive, and it does not
/// have to be: anything opening `{\*` is skipped by the rule the specification
/// gives for control words a reader does not know.
const NOT_PROSE: [&str; 14] = [
    "fonttbl",
    "colortbl",
    "stylesheet",
    "listtable",
    "listoverridetable",
    "rsidtbl",
    "info",
    "pict",
    "object",
    "themedata",
    "colorschememapping",
    "latentstyles",
    "datastore",
    "filetbl",
];

/// Whether this is rich text at all.
///
/// Two files in the corpus measured are plain prose under a `.rtf` name. Run
/// through the extractor those lose their line ends, since a real RTF writes
/// its line breaks as `\par` and its own newlines are markup layout.
pub fn is_rtf(source: &str) -> bool {
    // A UTF-8 byte order mark reads as these three characters once the file has
    // been decoded as the codepage, and a document can carry one.
    source
        .trim_start()
        .trim_start_matches("\u{00EF}\u{00BB}\u{00BF}")
        .trim_start()
        .starts_with("{\\rtf")
}

/// The prose in an RTF document, with its line breaks.
///
/// Tolerant by design. A file that stops early, closes too few groups, or uses
/// control words this does not know still yields everything up to the problem,
/// because a readme that is nine tenths readable is worth more than a refusal.
pub fn text_of(source: &str) -> String {
    let mut out = String::new();
    let mut chars = source.chars().peekable();

    let mut depth = 0_usize;
    // The depth of the group being skipped, while one is being skipped.
    let mut skipping: Option<usize> = None;
    // How many characters follow a `\uN` as the fallback for readers that
    // cannot show it. Set by `\ucN`, and one until something says otherwise.
    let mut fallback_chars = 1_usize;
    let mut dropping = 0_usize;
    // A destination is named by the first control word inside its group, so
    // only the word in that position can start a skip.
    let mut at_group_start = false;

    while let Some(c) = chars.next() {
        match c {
            '{' => {
                depth += 1;
                at_group_start = true;
            }
            '}' => {
                if skipping == Some(depth) {
                    skipping = None;
                }
                depth = depth.saturating_sub(1);
                at_group_start = false;
            }
            // Raw line ends in the file are layout of the markup, not of the
            // text. `\par` is what a line break in the document is written as.
            '\r' | '\n' => {}
            '\\' => {
                let control = read_control(&mut chars);
                let opening = at_group_start;
                at_group_start = false;

                match control {
                    Control::Word { name, number } => {
                        if skipping.is_some() {
                            // Already inside one, and the depth to resume at is
                            // the outer group's. A font table holds a `{\*\panose}`
                            // per font, and taking the inner depth here resumes
                            // at its closing brace with the rest of the table
                            // still to come.
                            continue;
                        }
                        if opening && (name == "*" || NOT_PROSE.contains(&name.as_str())) {
                            skipping = Some(depth);
                            continue;
                        }
                        match name.as_str() {
                            "par" | "line" | "sect" => out.push('\n'),
                            "tab" => out.push('\t'),
                            "uc" => {
                                fallback_chars = number.unwrap_or(1).max(0).try_into().unwrap_or(1);
                            }
                            "u" => {
                                if let Some(one) = unicode_at(number) {
                                    out.push(one);
                                }
                                dropping = fallback_chars;
                            }
                            _ => {}
                        }
                    }
                    Control::Hex(byte) => {
                        if skipping.is_none() {
                            if dropping > 0 {
                                dropping -= 1;
                            } else {
                                // Through the same table the file's own bytes
                                // came through, since this escape is a byte in
                                // the document's codepage and not a codepoint.
                                out.push_str(&decode_text(&[byte], TextEncoding::Windows1252));
                            }
                        }
                    }
                    Control::Literal(one) => {
                        if skipping.is_none() {
                            out.push(one);
                        }
                    }
                    Control::Nothing => {}
                }
            }
            _ => {
                at_group_start = false;
                if skipping.is_none() {
                    if dropping > 0 {
                        dropping -= 1;
                    } else {
                        out.push(c);
                    }
                }
            }
        }
    }
    out
}

/// What followed a backslash.
#[derive(Debug, PartialEq, Eq)]
enum Control {
    /// A control word, with its number where it had one.
    Word {
        /// The word itself, or `*` for the ignore-this-group marker.
        name: String,
        /// The number after it, which several words take as a parameter.
        number: Option<i32>,
    },
    /// A `\'hh` escape, holding one byte in the document's codepage.
    Hex(u8),
    /// A backslash, brace, or other character standing for itself.
    Literal(char),
    /// A control this does not act on.
    Nothing,
}

/// Reads one control sequence, the backslash having been taken already.
fn read_control(chars: &mut std::iter::Peekable<std::str::Chars>) -> Control {
    let Some(&first) = chars.peek() else {
        return Control::Nothing;
    };

    if first.is_ascii_alphabetic() {
        let mut name = String::new();
        while let Some(one) = chars.next_if(char::is_ascii_alphabetic) {
            name.push(one);
        }
        let mut digits = String::new();
        if let Some(sign) = chars.next_if(|one| *one == '-') {
            digits.push(sign);
        }
        while let Some(one) = chars.next_if(char::is_ascii_digit) {
            digits.push(one);
        }
        // One space after a control word is its terminator and not text. Any
        // space after that is.
        chars.next_if(|one| *one == ' ');
        return Control::Word {
            name,
            number: digits.parse().ok(),
        };
    }

    let Some(taken) = chars.next() else {
        return Control::Nothing;
    };
    match taken {
        '\'' => {
            let mut hex = String::new();
            for _ in 0..2 {
                match chars.next_if(char::is_ascii_hexdigit) {
                    Some(one) => hex.push(one),
                    None => break,
                }
            }
            u8::from_str_radix(&hex, 16).map_or(Control::Nothing, Control::Hex)
        }
        '\\' | '{' | '}' => Control::Literal(taken),
        // A non-breaking space and the two hyphens, which are prose.
        '~' => Control::Literal('\u{00A0}'),
        '_' => Control::Literal('-'),
        '-' => Control::Nothing,
        // A backslash at a line end is how some writers break a paragraph.
        '\r' | '\n' => Control::Word {
            name: "par".to_owned(),
            number: None,
        },
        '*' => Control::Word {
            name: "*".to_owned(),
            number: None,
        },
        _ => Control::Nothing,
    }
}

/// The character a `\uN` escape names.
///
/// RTF writes this signed, so a codepoint above 32767 arrives negative and is
/// read back by wrapping. Anything that is not a character, such as half a
/// surrogate pair, yields nothing rather than a replacement mark.
fn unicode_at(number: Option<i32>) -> Option<char> {
    let signed = number?;
    // 65536 is the wrap the negative form means, not an adjustment.
    let code = if signed < 0 { signed + 65_536 } else { signed };
    char::from_u32(u32::try_from(code).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The prose comes out and the markup does not.
    #[test]
    fn the_words_survive_and_the_markup_does_not() {
        let source = r"{\rtf1\ansi\deff0{\fonttbl{\f0\froman Times New Roman;}}\f0\fs24 Install into Override.\par}";

        let text = text_of(source);

        assert!(text.contains("Install into Override."), "{text:?}");
        assert!(
            !text.contains("Times New Roman"),
            "the font table leaked: {text:?}"
        );
        assert!(!text.contains("rtf1") && !text.contains("fs24"), "{text:?}");
    }

    /// Every paragraph break becomes a line break.
    ///
    /// The whole reason to render this rather than show the source. Without it
    /// a readme's install steps arrive as one paragraph with the last word of
    /// each step run into the first word of the next.
    #[test]
    fn paragraph_breaks_become_line_breaks() {
        let source = r"{\rtf1 Step one.\par Step two.\par Step three.}";

        let text = text_of(source);

        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        assert_eq!(lines, ["Step one.", "Step two.", "Step three."], "{text:?}");
    }

    /// A file that does not close its groups still yields what it had.
    ///
    /// Half the rich text in the corpus measured ends with trailing whitespace
    /// after the last brace, and a reader that demands a well formed document
    /// refuses those outright.
    #[test]
    fn an_unclosed_document_still_reads() {
        assert!(text_of(r"{\rtf1 Install into Override.").contains("Install into Override."));
        assert!(
            text_of("{\\rtf1 Install into Override.}\r\n\r\n").contains("Install into Override.")
        );
    }

    /// A group marked ignorable is skipped whole, however deep it nests.
    #[test]
    fn an_ignorable_group_is_skipped_whole() {
        let source = r"{\rtf1 Before {\*\generator WordPad 10.0;{\nested junk}} after.}";

        let text = text_of(source);

        assert!(text.contains("Before"), "{text:?}");
        assert!(text.contains("after."), "{text:?}");
        assert!(!text.contains("WordPad"), "the generator leaked: {text:?}");
        assert!(!text.contains("junk"), "a nested group leaked: {text:?}");
    }

    /// A skipped group holding another skippable group stays skipped.
    ///
    /// What a real font table looks like: every font carries a `{\*\panose}`,
    /// and taking that inner group's depth as the one to resume at ends the
    /// skip at its closing brace, with the font names still to come. That is
    /// how a list of every typeface installed on the author's machine arrives
    /// at the top of a readme.
    #[test]
    fn a_skipped_group_is_not_ended_early_by_one_inside_it() {
        let source = r"{\rtf1{\fonttbl{\f0\froman{\*\panose 02020603}Times New Roman;}\
{\f1\fswiss{\*\panose 020f0502}Calibri;}}The readme starts here.}";

        let text = text_of(source);

        assert!(text.contains("The readme starts here."), "{text:?}");
        assert!(
            !text.contains("Times New Roman") && !text.contains("Calibri"),
            "the font table resumed after an inner group: {text:?}"
        );
    }

    /// Text after a skipped group is not swallowed with it.
    ///
    /// The font table is the first thing in every real document, so a skip that
    /// runs past its closing brace loses the entire readme rather than a line.
    #[test]
    fn the_document_resumes_after_a_font_table() {
        let source = r"{\rtf1{\fonttbl{\f0 Arial;}{\f1 Courier;}}The readme starts here.}";
        assert!(
            text_of(source).contains("The readme starts here."),
            "{:?}",
            text_of(source)
        );
    }

    /// A codepage escape becomes the character somebody typed.
    #[test]
    fn a_hex_escape_is_decoded_as_windows_text() {
        // 0x92 is a curly apostrophe and 0xE9 an accented e in Windows-1252.
        let text = text_of(r"{\rtf1 Jolee\'92s caf\'e9}");

        assert!(text.contains('\u{2019}'), "{text:?}");
        assert!(text.contains('\u{00E9}'), "{text:?}");
        assert!(!text.contains('\u{FFFD}'), "{text:?}");
    }

    /// A unicode escape wins, and its fallback character is dropped.
    ///
    /// 8217 is a curly apostrophe, and the `?` after it is what a reader that
    /// cannot show one is meant to use instead. Keeping both gives `Jedi?s`
    /// with the apostrophe in front of it.
    #[test]
    fn a_unicode_escape_replaces_its_fallback() {
        let text = text_of("{\\rtf1\\uc1 Dark Jedi\\u8217?s robe}");

        assert!(text.contains("Dark Jedi\u{2019}s robe"), "{text:?}");
        assert!(
            !text.contains("?s"),
            "the fallback was kept as well: {text:?}"
        );
    }

    /// Prose under a `.rtf` name is not rich text.
    ///
    /// It reads as one long line otherwise, since this drops the newlines a
    /// real document uses for markup layout.
    #[test]
    fn plain_prose_is_not_taken_for_rich_text() {
        assert!(!is_rtf(
            "~~~~~~~\r\nGaffi Stick Improvement ReadMe\r\n~~~~~~~\r\n"
        ));
        assert!(is_rtf(r"{\rtf1\ansi Install into Override.}"));
        assert!(is_rtf("\r\n  {\\rtf1 leading space}"));
        assert!(is_rtf(
            "\u{00EF}\u{00BB}\u{00BF}{\\rtf1 after a byte order mark}"
        ));
    }

    /// Escaped braces and backslashes are text.
    #[test]
    fn an_escaped_brace_is_a_brace() {
        assert_eq!(text_of(r"{\rtf1 a \{b\} c\\d}"), "a {b} c\\d");
    }

    /// A control word's terminating space goes, and the next one stays.
    ///
    /// `\f0 Times` is the font zero followed by the word, and `\par  x` is a
    /// break followed by a space then an x. Eating both leaves words joined.
    #[test]
    fn only_the_first_space_after_a_control_word_is_eaten() {
        assert_eq!(text_of(r"{\rtf1\f0 one\par  two}"), "one\n two");
    }
}
