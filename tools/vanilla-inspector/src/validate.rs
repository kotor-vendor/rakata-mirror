//! `validate <format>`: does the corpus round-trip cleanly?
//!
//! One home for every "read it, write it, compare" question, one
//! subcommand per format. What round-tripping means is the format's own
//! business: MDL is byte-exact write plus a structural re-read, and other
//! formats bring whatever check turns out to be right for them.
//!
//! A command belongs here rather than beside `inspect` if it walks the whole
//! corpus, which is visible in whether it takes a thread count.

use std::path::PathBuf;

use clap::Subcommand;

/// Corpus round-trip validation, one variant per format.
#[derive(Subcommand)]
pub enum ValidateCommand {
    /// Round-trip every GFF resource in the install through its typed view.
    ///
    /// Reports changed values, labels written that no file contains, and
    /// labels files contain that no view writes. All three are observations;
    /// see the module docs for the false positives to expect.
    Gff {
        /// Also sweep a directory of saves.
        ///
        /// Two things at once. Labels fold into one census, since a label
        /// written only into a saved form reads as invented until saves are
        /// included. Changed values are reported apart, because the install
        /// was authored by the toolset and a save by the engine, and nothing
        /// else compares a saved form's values at all.
        #[arg(long)]
        saves: Option<PathBuf>,
    },
    /// Compare every list's element struct ids against what its schema
    /// declares.
    ///
    /// A struct id is read as a discriminator by several formats and by no
    /// label search, so a writer inventing one changes the file with nothing
    /// else reporting it. A disagreement here is either a wrong declaration
    /// or a wrong writer.
    StructIds {
        /// Also sweep the GFFs inside a directory of saves.
        ///
        /// Reported as its own corpus rather than folded in. The install ships
        /// no saved object form, so every list under a saved creature,
        /// placeable or store is unreachable without this and reads as
        /// declared-but-never-carried.
        #[arg(long)]
        saves: Option<PathBuf>,
    },
    /// Re-serialise every GFF's parsed tree and compare against its own bytes.
    ///
    /// Answers whether opening a file and saving it untouched would rewrite
    /// it. Reports layout differences apart from lossy ones and never adds
    /// them: the first says a document must keep its source bytes, the second
    /// says the writer is dropping something.
    Bytes {
        /// Also sweep the GFFs inside a directory of saves.
        ///
        /// Reported as its own corpus rather than folded in, since a save's
        /// provenance is not the install's.
        #[arg(long)]
        saves: Option<PathBuf>,
    },
    /// Round-trip every model in the install.
    Mdl {
        /// Parse only: skip the write, re-read and diff.
        ///
        /// Use while iterating on a reader change; drop it when iterating
        /// on a writer change, since the write path is what it skips.
        #[arg(long, conflicts_with = "ascii")]
        quick: bool,
        /// Round-trip through the ASCII representation instead of binary.
        #[arg(long)]
        ascii: bool,
    },
}
