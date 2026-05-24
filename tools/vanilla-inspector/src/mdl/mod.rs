//! MDL/MDX model format inspection subcommands.

pub mod ascii_corpus;
pub mod compare;
pub mod corpus;
pub mod extract;
pub mod inspect;
pub mod rewrite_all;
pub mod stats;

use std::path::PathBuf;

use clap::Subcommand;

/// Available MDL inspection subcommands.
#[derive(Subcommand)]
pub enum MdlCommand {
    /// Extract an MDL+MDX pair from game archives.
    Extract {
        /// Resource reference name of the model.
        resref: String,
        /// Output directory (default: current directory).
        #[arg(long, default_value = ".")]
        output: PathBuf,
    },
    /// Roundtrip a single model and show byte-level diff.
    Inspect {
        /// Resource reference name of the model.
        resref: String,
        /// Output directory for roundtrip artifacts.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Binary roundtrip validation across the entire model corpus.
    Corpus {
        /// Skip the write + re-read + diff step and report parse
        /// coverage only. Much faster; use when iterating on a
        /// reader change rather than a writer change.
        #[arg(long)]
        quick: bool,
    },
    /// ASCII roundtrip validation across the entire model corpus.
    AsciiCorpus,
    /// Rewrite all MDL+MDX files through the reader/writer pipeline to an output directory.
    RewriteAll {
        /// Output directory for rewritten files.
        output: PathBuf,
    },
}
