//! `validate <format>`: does the corpus round-trip cleanly?
//!
//! One home for every "read it, write it, compare" question, one
//! subcommand per format. What round-tripping means is the format's own
//! business: MDL is byte-exact write plus a structural re-read, and other
//! formats bring whatever check turns out to be right for them.
//!
//! A command belongs here rather than beside `inspect` if it walks the whole
//! corpus, which is visible in whether it takes a thread count.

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
        /// Also fold a directory of saves into the comparison.
        ///
        /// Saves carry object forms the install never ships, so a label
        /// written only into a saved form reads as invented until they are
        /// included. Without this the install is the whole corpus and the
        /// "written but in no file" column is an overcount.
        #[arg(long)]
        saves: Option<std::path::PathBuf>,
    },
    /// Hash what each view emits, so a change to a view can be diffed.
    ///
    /// Answers "did this change alter what we write", which is narrower than
    /// `validate gff`'s "is what we write faithful". One line per resource,
    /// so a diff names the resource rather than only the count.
    Emitted {
        /// Restrict to one view by name, e.g. `Uti`. Omit for all fourteen.
        #[arg(long)]
        view: Option<String>,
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
