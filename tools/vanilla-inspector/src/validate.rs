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
